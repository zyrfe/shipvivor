//! With the `dev-tools` feature: frame timings for every sitting, written as the game runs
//! to `work/perf/`, so slow moments can be found again and builds compared sea by sea.
//!
//! Each launch writes two files, named by its UTC stamp:
//! - `<stamp>.perf.jsonl`: a `header` line (build, GPU, window), then one `second` line for
//!   each second of wall clock: frame-time percentiles and a histogram, CPU time on the game
//!   and render threads, GPU time, and what was on screen (run, sea, ships afloat, shells in
//!   flight, smoke). Percentiles can't be merged across seconds; the histograms can.
//! - `<stamp>.frames`: every frame, as three little-endian `u16` in 50 µs units: the whole
//!   frame, the game thread's update, and the render thread's work. The `frames` count on
//!   each `second` line says how many records belong to it.
//!
//! GPU time is read from two timestamps written around each frame's command buffers. Apple
//! GPUs only take timestamps at pass boundaries, which rules out Bevy's per-pass timer
//! there, so this times the whole frame instead: a compute pass at either end, each with
//! one do-nothing dispatch. An empty pass is dropped by the driver, timestamps and all.

use crate::state::{Campaign, Encounter};
use crate::telemetry::Logbook;
use bevy::prelude::*;
use bevy::render::render_resource::{
    BufferDescriptor, BufferUsages, CommandEncoderDescriptor, ComputePassDescriptor, MapMode,
};
use bevy::render::renderer::{
    PendingCommandBuffers, RenderAdapterInfo, RenderDevice, RenderGraph, RenderGraphSystems,
    RenderQueue,
};
use bevy::render::{GpuResourceAppExt, Render, RenderApp, RenderSystems};
use bevy::window::PrimaryWindow;
use serde::Serialize;
use std::fs::File;
use std::io::{BufWriter, Write as _};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Instant, SystemTime};

/// The perf folder inside the project, wherever the game is launched from.
const FOLDER: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/work/perf");
/// Upper edges of the frame-time histogram's buckets, in ms; the last bucket is open.
/// 240, 120, 90, 60, 50, 40, 30, 25, 20, 15, 12, 10, 6.7, 4 and 2 fps.
const BUCKETS: [f32; 15] = [
    4.2, 8.3, 11.1, 16.7, 20., 25., 33.3, 40., 50., 66.7, 83.3, 100., 150., 250., 500.,
];
/// A frame record's unit, in ms. `u16` then holds up to about 3.3 s.
const UNIT_MS: f32 = 0.05;
/// Frames whose GPU timestamps can be in flight at once. At 20 fps, 4 left whole seconds
/// untimed while the readbacks caught up.
const SLOTS: usize = 8;
/// Where a resolved pair of timestamps lands in the resolve buffer: wgpu wants 256-byte steps.
const RESOLVE_STRIDE: u64 = 256;
/// The bracket passes' one dispatch: something for the timestamps to stand on.
const NOTHING: &str = "@compute @workgroup_size(1) fn main() {}";

pub struct PerfPlugin;
impl Plugin for PerfPlugin {
    fn build(&self, app: &mut App) {
        if !cfg!(feature = "dev-tools") {
            return;
        }
        let inbox = Inbox::default();
        app.insert_resource(inbox.clone())
            .insert_resource(PerfLog::new(Some(PathBuf::from(FOLDER))))
            .add_systems(First, begin_frame)
            .add_systems(Last, end_frame);
        if let Some(render_app) = app.get_sub_app_mut(RenderApp) {
            render_app
                .insert_resource(inbox)
                .init_resource::<RenderClock>()
                .add_systems(Render, render_begin.before(RenderSystems::ExtractCommands))
                .add_systems(Render, render_end.in_set(RenderSystems::PostCleanup))
                .add_systems(RenderGraph, gpu_begin.in_set(RenderGraphSystems::Begin))
                .add_systems(
                    RenderGraph,
                    gpu_end
                        .after(RenderGraphSystems::Render)
                        .before(RenderGraphSystems::Submit),
                )
                .add_systems(RenderGraph, gpu_map.in_set(RenderGraphSystems::Finish));
        }
    }

    fn finish(&self, app: &mut App) {
        if !cfg!(feature = "dev-tools") {
            return;
        }
        if let Some(render_app) = app.get_sub_app_mut(RenderApp) {
            render_app.init_gpu_resource::<GpuTimer>();
        }
    }
}

/// What the render thread hands the game thread: its CPU time and the GPU's, per frame.
#[derive(Resource, Clone, Default)]
struct Inbox(Arc<Mutex<Timings>>);
#[derive(Default)]
struct Timings {
    render_ms: Vec<f32>,
    gpu_ms: Vec<f32>,
    /// Whether the GPU can be timed at all, once the render device is known.
    gpu_timed: Option<bool>,
}

// ---- The render thread ---------------------------------------------------------------

#[derive(Resource, Default)]
struct RenderClock(Option<Instant>);

fn render_begin(mut clock: ResMut<RenderClock>) {
    clock.0 = Some(Instant::now());
}

fn render_end(clock: Res<RenderClock>, inbox: Res<Inbox>) {
    if let Some(began) = clock.0 {
        let ms = began.elapsed().as_secs_f32() * 1000.;
        inbox.0.lock().unwrap().render_ms.push(ms);
    }
}

const FREE: u8 = 0;
const SUBMITTED: u8 = 1;
const MAPPING: u8 = 2;
const READY: u8 = 3;
const FAILED: u8 = 4;

/// Two timestamps a frame, around everything the frame submits, read back a few frames on.
#[derive(Resource)]
struct GpuTimer {
    /// `None` when the device can't take timestamps.
    gear: Option<TimerGear>,
    /// The slot this frame writes, between `gpu_begin` and `gpu_map`.
    current: Option<usize>,
    next: usize,
}
struct TimerGear {
    queries: wgpu::QuerySet,
    nothing: wgpu::ComputePipeline,
    resolve: wgpu::Buffer,
    reads: Vec<wgpu::Buffer>,
    states: Vec<Arc<AtomicU8>>,
    /// Nanoseconds a timestamp tick.
    period_ns: f32,
}

impl FromWorld for GpuTimer {
    fn from_world(world: &mut World) -> Self {
        let device = world.resource::<RenderDevice>();
        let usable = device.features().contains(wgpu::Features::TIMESTAMP_QUERY);
        let gear = usable.then(|| {
            let raw = device.wgpu_device();
            let module = raw.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some("perf_nothing"),
                source: wgpu::ShaderSource::Wgsl(NOTHING.into()),
            });
            TimerGear {
                nothing: raw.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                    label: Some("perf_nothing"),
                    layout: None,
                    module: &module,
                    entry_point: Some("main"),
                    compilation_options: Default::default(),
                    cache: None,
                }),
                queries: raw.create_query_set(&wgpu::QuerySetDescriptor {
                    label: Some("perf_frame_timestamps"),
                    ty: wgpu::QueryType::Timestamp,
                    count: (SLOTS * 2) as u32,
                }),
                resolve: raw.create_buffer(&BufferDescriptor {
                    label: Some("perf_resolve"),
                    size: RESOLVE_STRIDE * SLOTS as u64,
                    usage: BufferUsages::QUERY_RESOLVE | BufferUsages::COPY_SRC,
                    mapped_at_creation: false,
                }),
                reads: (0..SLOTS)
                    .map(|_| {
                        raw.create_buffer(&BufferDescriptor {
                            label: Some("perf_read"),
                            size: 16,
                            usage: BufferUsages::COPY_DST | BufferUsages::MAP_READ,
                            mapped_at_creation: false,
                        })
                    })
                    .collect(),
                states: (0..SLOTS).map(|_| Arc::new(AtomicU8::new(FREE))).collect(),
                period_ns: world.resource::<RenderQueue>().get_timestamp_period(),
            }
        });
        if let Some(inbox) = world.get_resource::<Inbox>() {
            inbox.0.lock().unwrap().gpu_timed = Some(gear.is_some());
        }
        Self {
            gear,
            current: None,
            next: 0,
        }
    }
}

impl TimerGear {
    /// A pass that does nothing but write a timestamp at its start or its end.
    fn bracket(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        label: &str,
        start: Option<u32>,
        end: Option<u32>,
    ) {
        let mut pass = encoder.begin_compute_pass(&ComputePassDescriptor {
            label: Some(label),
            timestamp_writes: Some(wgpu::ComputePassTimestampWrites {
                query_set: &self.queries,
                beginning_of_pass_write_index: start,
                end_of_pass_write_index: end,
            }),
        });
        pass.set_pipeline(&self.nothing);
        pass.dispatch_workgroups(1, 1, 1);
    }
}

/// Collects the frames read back since last time, then opens this frame's bracket.
fn gpu_begin(
    timer: Option<ResMut<GpuTimer>>,
    device: Res<RenderDevice>,
    mut pending: ResMut<PendingCommandBuffers>,
    inbox: Res<Inbox>,
) {
    let Some(mut timer) = timer else { return };
    let timer = &mut *timer;
    timer.current = None;
    let Some(gear) = &timer.gear else { return };
    for (read, state) in gear.reads.iter().zip(&gear.states) {
        match state.load(Ordering::Acquire) {
            READY => {
                let ticks = {
                    let view = read.get_mapped_range(..).expect("mapped for reading");
                    let at = |i: usize| u64::from_le_bytes(view[i..i + 8].try_into().unwrap());
                    at(8).checked_sub(at(0))
                };
                read.unmap();
                state.store(FREE, Ordering::Release);
                let ms = ticks.map(|t| t as f64 * f64::from(gear.period_ns) / 1e6);
                if let Some(ms) = ms.filter(|ms| (0.0..2000.).contains(ms)) {
                    inbox.0.lock().unwrap().gpu_ms.push(ms as f32);
                }
            }
            FAILED => state.store(FREE, Ordering::Release),
            _ => {}
        }
    }
    let slot = timer.next;
    if gear.states[slot].load(Ordering::Acquire) != FREE {
        // The GPU is more than `SLOTS` frames behind: leave this frame untimed.
        return;
    }
    let mut encoder = device.create_command_encoder(&CommandEncoderDescriptor {
        label: Some("perf_begin"),
    });
    gear.bracket(&mut encoder, "perf_begin", Some(slot as u32 * 2), None);
    pending.push_encoder(encoder, "perf_begin");
    timer.current = Some(slot);
    timer.next = (slot + 1) % SLOTS;
}

/// Closes the bracket after everything the frame renders, and copies the pair out.
fn gpu_end(
    timer: Option<Res<GpuTimer>>,
    device: Res<RenderDevice>,
    mut pending: ResMut<PendingCommandBuffers>,
) {
    let Some(timer) = timer else { return };
    let (Some(gear), Some(slot)) = (&timer.gear, timer.current) else {
        return;
    };
    let mut encoder = device.create_command_encoder(&CommandEncoderDescriptor {
        label: Some("perf_end"),
    });
    gear.bracket(&mut encoder, "perf_end", None, Some(slot as u32 * 2 + 1));
    let first = slot as u32 * 2;
    let offset = RESOLVE_STRIDE * slot as u64;
    encoder.resolve_query_set(&gear.queries, first..first + 2, &gear.resolve, offset);
    encoder.copy_buffer_to_buffer(&gear.resolve, offset, &gear.reads[slot], 0, 16);
    pending.push_encoder(encoder, "perf_end");
    gear.states[slot].store(SUBMITTED, Ordering::Release);
}

/// Once the frame is submitted, asks for its timestamps back.
fn gpu_map(timer: Option<ResMut<GpuTimer>>) {
    let Some(mut timer) = timer else { return };
    let Some(slot) = timer.current.take() else {
        return;
    };
    let Some(gear) = &timer.gear else { return };
    let state = gear.states[slot].clone();
    if state.load(Ordering::Acquire) != SUBMITTED {
        return;
    }
    state.store(MAPPING, Ordering::Release);
    gear.reads[slot].map_async(MapMode::Read, .., move |result| {
        state.store(if result.is_ok() { READY } else { FAILED }, Ordering::Release);
    });
}

// ---- The game thread -----------------------------------------------------------------

#[derive(Resource)]
pub struct PerfLog {
    folder: Option<PathBuf>,
    stamp: String,
    out: Option<Out>,
    /// Set once the header has been written, or found impossible to write.
    opened: bool,
    launched: Instant,
    update_began: Option<Instant>,
    second: Second,
}
struct Out {
    lines: BufWriter<File>,
    frames: BufWriter<File>,
}

#[derive(Default)]
struct Second {
    began: Option<Instant>,
    frame_ms: Vec<f32>,
    update_ms: Vec<f32>,
    render_ms: Vec<f32>,
    gpu_ms: Vec<f32>,
}

impl PerfLog {
    fn new(folder: Option<PathBuf>) -> Self {
        Self {
            folder,
            stamp: crate::snapshot::timestamp(SystemTime::now()).0,
            out: None,
            opened: false,
            launched: Instant::now(),
            update_began: None,
            second: Second::default(),
        }
    }
}

fn begin_frame(mut log: ResMut<PerfLog>) {
    log.update_began = Some(Instant::now());
}

#[derive(Serialize)]
struct Header<'a> {
    kind: &'static str,
    stamp: &'a str,
    build: Option<&'static str>,
    profile: &'static str,
    os: &'static str,
    arch: &'static str,
    cpus: usize,
    gpu: Option<String>,
    backend: Option<String>,
    driver: Option<String>,
    gpu_timed: Option<bool>,
    frame_unit_ms: f32,
    buckets_ms: &'static [f32],
}

#[derive(Serialize)]
struct Line<'a> {
    kind: &'static str,
    /// Seconds since launch.
    t: f32,
    run: Option<&'a str>,
    screen: String,
    mode: String,
    sea: String,
    round: usize,
    /// Seconds sailed this leg.
    clock: f32,
    focused: bool,
    /// Physical pixels.
    w: u32,
    h: u32,
    frames: usize,
    frame: Stats,
    hist: [u16; 16],
    update: Option<Stats>,
    render: Option<Stats>,
    gpu: Option<Stats>,
    load: Load,
}

#[derive(Serialize)]
struct Stats {
    p50: f32,
    p95: f32,
    max: f32,
}
impl Stats {
    fn of(samples: &[f32]) -> Option<Self> {
        if samples.is_empty() {
            return None;
        }
        let mut sorted = samples.to_vec();
        sorted.sort_by(f32::total_cmp);
        let at = |q: f32| sorted[((sorted.len() - 1) as f32 * q).round() as usize];
        Some(Self {
            p50: round2(at(0.5)),
            p95: round2(at(0.95)),
            max: round2(sorted[sorted.len() - 1]),
        })
    }
}

#[derive(Serialize)]
struct Load {
    afloat: usize,
    shots: usize,
    torpedoes: usize,
    missiles: usize,
    planes: usize,
    soot: usize,
    slicks: usize,
    ice: usize,
    effects: usize,
    entities: usize,
    meshes_visible: usize,
    zoom: f32,
}

fn round2(x: f32) -> f32 {
    (x * 100.).round() / 100.
}

fn histogram(frame_ms: &[f32]) -> [u16; 16] {
    let mut hist = [0u16; 16];
    for &ms in frame_ms {
        let bucket = BUCKETS.iter().position(|&edge| ms < edge).unwrap_or(15);
        hist[bucket] = hist[bucket].saturating_add(1);
    }
    hist
}

fn units(ms: f32) -> u16 {
    (ms / UNIT_MS).round().clamp(0., f32::from(u16::MAX)) as u16
}

#[allow(clippy::too_many_arguments)]
fn end_frame(
    mut log: ResMut<PerfLog>,
    inbox: Res<Inbox>,
    time: Res<Time<Real>>,
    run: Res<Campaign>,
    battle: Res<Encounter>,
    logbook: Option<Res<Logbook>>,
    view: Res<crate::camera::ShipView>,
    window: Option<Single<&Window, With<PrimaryWindow>>>,
    adapter: Option<Res<RenderAdapterInfo>>,
    entities: Query<Entity>,
    meshes: Query<&ViewVisibility, With<Mesh3d>>,
) {
    let log = &mut *log;
    let frame_ms = time.delta_secs() * 1000.;
    let update_ms = log
        .update_began
        .take()
        .map(|began| began.elapsed().as_secs_f32() * 1000.);
    let (render_ms, gpu_timed) = {
        let mut timings = inbox.0.lock().unwrap();
        log.second.gpu_ms.append(&mut timings.gpu_ms);
        let render: Vec<f32> = std::mem::take(&mut timings.render_ms);
        (render, timings.gpu_timed)
    };
    // The render thread works on the frame before; its latest is the nearest match.
    let render_last = render_ms.last().copied();
    log.second.render_ms.extend(render_ms);
    // The first frame after launch measures nothing.
    if frame_ms <= 0. {
        return;
    }

    if !log.opened {
        // Wait for the render device, so the header can name the GPU.
        if adapter.is_none() {
            return;
        }
        log.opened = true;
        log.out = log.folder.as_ref().and_then(|folder| {
            std::fs::create_dir_all(folder).ok()?;
            let lines = File::create(folder.join(format!("{}.perf.jsonl", log.stamp))).ok()?;
            let frames = File::create(folder.join(format!("{}.frames", log.stamp))).ok()?;
            Some(Out {
                lines: BufWriter::new(lines),
                frames: BufWriter::new(frames),
            })
        });
        let info = adapter.as_deref();
        let header = Header {
            kind: "header",
            stamp: &log.stamp,
            build: crate::ui::BUILD,
            profile: if cfg!(debug_assertions) { "debug" } else { "release" },
            os: std::env::consts::OS,
            arch: std::env::consts::ARCH,
            cpus: std::thread::available_parallelism().map_or(0, |n| n.get()),
            gpu: info.map(|i| i.name.clone()),
            backend: info.map(|i| format!("{:?}", i.backend)),
            driver: info.map(|i| format!("{} {}", i.driver, i.driver_info).trim().to_owned()),
            gpu_timed,
            frame_unit_ms: UNIT_MS,
            buckets_ms: &BUCKETS,
        };
        if let Some(out) = log.out.as_mut() {
            let _ = serde_json::to_writer(&mut out.lines, &header);
            let _ = out.lines.write_all(b"\n");
        }
    }

    let update = update_ms.unwrap_or(0.);
    let render = render_last.unwrap_or(0.);
    if let Some(out) = log.out.as_mut() {
        for value in [frame_ms, update, render] {
            let _ = out.frames.write_all(&units(value).to_le_bytes());
        }
    }
    log.second.frame_ms.push(frame_ms);
    log.second.update_ms.extend(update_ms);

    let now = Instant::now();
    let began = *log.second.began.get_or_insert(now);
    if now.duration_since(began).as_secs_f32() < 1. {
        return;
    }
    let second = std::mem::take(&mut log.second);
    log.second.began = Some(now);

    let (w, h, focused) = window.as_deref().map_or((0, 0, false), |w| {
        (w.physical_width(), w.physical_height(), w.focused)
    });
    let line = Line {
        kind: "second",
        t: round2(log.launched.elapsed().as_secs_f32()),
        run: logbook.as_deref().and_then(Logbook::code),
        screen: format!("{:?}", run.screen()),
        mode: format!("{:?}", run.mode),
        sea: format!("{:?}", run.stage),
        round: run.stage.round(),
        clock: round2(run.elapsed),
        focused,
        w,
        h,
        frames: second.frame_ms.len(),
        frame: Stats::of(&second.frame_ms).expect("a frame was just pushed"),
        hist: histogram(&second.frame_ms),
        update: Stats::of(&second.update_ms),
        render: Stats::of(&second.render_ms),
        gpu: Stats::of(&second.gpu_ms),
        load: Load {
            afloat: battle.raiders().iter().filter(|r| r.afloat()).count(),
            shots: battle.shots().len(),
            torpedoes: battle.torpedoes().len(),
            missiles: battle.missiles().len(),
            planes: battle.harriers().len()
                + battle.warplanes().len()
                + battle.floatplanes().len()
                + battle.spotters().len(),
            soot: battle.soot().len(),
            slicks: battle.slicks().len(),
            ice: battle.icebergs().len(),
            effects: battle.effects().len(),
            entities: entities.iter().len(),
            meshes_visible: meshes.iter().filter(|v| v.get()).count(),
            zoom: round2(view.zoom),
        },
    };
    if let Some(out) = log.out.as_mut() {
        let _ = serde_json::to_writer(&mut out.lines, &line);
        let _ = out.lines.write_all(b"\n");
        let _ = out.lines.flush();
        let _ = out.frames.flush();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn histogram_buckets_by_upper_edge() {
        let hist = histogram(&[3., 16., 16.8, 55., 900.]);
        assert_eq!(hist[0], 1); // under 4.2 ms
        assert_eq!(hist[3], 1); // 11.1 to 16.7 ms
        assert_eq!(hist[4], 1); // 16.7 to 20 ms
        assert_eq!(hist[9], 1); // 50 to 66.7 ms
        assert_eq!(hist[15], 1); // 500 ms and over
        assert_eq!(hist.iter().map(|&n| u32::from(n)).sum::<u32>(), 5);
    }

    #[test]
    fn stats_read_percentiles_off_the_sorted_samples() {
        let samples: Vec<f32> = (1..=100).map(|n| n as f32).collect();
        let stats = Stats::of(&samples).unwrap();
        assert_eq!(stats.max, 100.);
        assert!((50.0..=51.0).contains(&stats.p50));
        assert!((95.0..=96.0).contains(&stats.p95));
        assert!(Stats::of(&[]).is_none());
    }

    #[test]
    fn frame_units_clamp_to_u16() {
        assert_eq!(units(16.7), 334);
        assert_eq!(units(10_000.), u16::MAX);
    }
}
