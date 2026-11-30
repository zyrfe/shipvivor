//! Models edited in Blender, drawn in place of the ones built in code. See models/README.md.
//!
//! Every model the game builds goes through [`authored`] with a key such as
//! `fleet/gun/Cruiser/2`. If `data/models/<library>.glb` holds a mesh by that name, it is used;
//! otherwise the code builds it as before. Only models edited in Blender are exported to those
//! files, so everything else stays code-built and keeps picking up code changes.
//!
//! `cargo run --release -- --export-models [dir]` writes every code-built model, with every
//! variant, to `<dir>/<library>.glb` (default `work/models`) for `models/blender/sync.py` to
//! shelve in the .blend files.

mod catalogue;
mod glb;

use bevy::{
    asset::RenderAssetUsages,
    mesh::{Indices, VertexAttributeValues},
    prelude::*,
    render::render_resource::PrimitiveTopology,
};
use std::{
    cell::RefCell,
    collections::{HashMap, HashSet},
    path::PathBuf,
    sync::{Mutex, OnceLock},
};

/// The .blend file (and exported .glb) a model lives in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Library {
    /// Ships, their parts and fittings, aircraft and ordnance.
    Ships,
    /// Terrain features, buildings, harbour and airfield works.
    Landscape,
    /// Crew and people, when there are any.
    Characters,
}

impl Library {
    pub(crate) const ALL: [Library; 3] = [Library::Ships, Library::Landscape, Library::Characters];

    fn stem(self) -> &'static str {
        match self {
            Library::Ships => "ships",
            Library::Landscape => "landscape",
            Library::Characters => "characters",
        }
    }
}

/// A model edited in Blender, and the hash of the code version it was edited from.
struct Edited {
    mesh: Mesh,
    code_hash: Option<String>,
}

thread_local! {
    /// Set while `--export-models` runs: every model asked for is recorded here, built in code.
    static CAPTURE: RefCell<Option<Vec<(String, Mesh)>>> = const { RefCell::new(None) };
}

/// The model for `key`: the Blender edit if there is one, otherwise `code()`.
pub(crate) fn authored(key: &str, code: impl FnOnce() -> Mesh) -> Mesh {
    let capturing = CAPTURE.with_borrow(Option::is_some);
    if capturing {
        let mesh = code();
        CAPTURE.with_borrow_mut(|c| {
            if let Some(c) = c {
                c.push((key.to_owned(), mesh.clone()));
            }
        });
        return mesh;
    }
    let Some(edited) = library().get(key) else {
        return code();
    };
    if cfg!(feature = "dev-tools") {
        warn_if_code_moved(key, edited, code);
    }
    edited.mesh.clone()
}

/// A model edited in Blender hides later code changes to it. Say so once per model, so a code
/// change that doesn't show up in the game isn't a mystery.
fn warn_if_code_moved(key: &str, edited: &Edited, code: impl FnOnce() -> Mesh) {
    static CHECKED: OnceLock<Mutex<HashSet<String>>> = OnceLock::new();
    let checked = CHECKED.get_or_init(Default::default);
    if !checked.lock().unwrap().insert(key.to_owned()) {
        return;
    }
    let Some(then) = &edited.code_hash else {
        return;
    };
    let now = code_hash(&code());
    if !then.is_empty() && *then != now {
        warn!(
            "Model {key}: its code changed after it was edited in Blender; the Blender version \
             is drawn. Run `models/pipeline.sh sync` to see the new code version beside it."
        );
    }
}

fn library() -> &'static HashMap<String, Edited> {
    static LIBRARY: OnceLock<HashMap<String, Edited>> = OnceLock::new();
    LIBRARY.get_or_init(|| {
        let mut all = HashMap::new();
        if std::env::var_os("SHIPVIVOR_CODE_MODELS").is_some() {
            info!("SHIPVIVOR_CODE_MODELS is set: every model is built in code");
            return all;
        }
        let Some(dir) = folder() else {
            return all;
        };
        for library in Library::ALL {
            let path = dir.join(format!("{}.glb", library.stem()));
            let Ok(bytes) = std::fs::read(&path) else {
                continue;
            };
            match glb::read(&bytes) {
                Ok(models) => {
                    if !models.is_empty() {
                        info!(
                            "{} model(s) edited in Blender from {}",
                            models.len(),
                            path.display()
                        );
                    }
                    for model in models {
                        let code_hash = model.code_hash.clone();
                        all.insert(
                            model.key.clone(),
                            Edited {
                                mesh: model.into_mesh(),
                                code_hash,
                            },
                        );
                    }
                }
                Err(error) => warn!("{}: {error}; its models are built in code", path.display()),
            }
        }
        all
    })
}

/// `SHIPVIVOR_MODELS_DIR`, then `data/models` beside the executable, then in the folder the
/// game was started from.
fn folder() -> Option<PathBuf> {
    if let Some(dir) = std::env::var_os("SHIPVIVOR_MODELS_DIR") {
        return Some(dir.into());
    }
    let beside = std::env::current_exe()
        .ok()
        .and_then(|exe| Some(exe.parent()?.join("data/models")));
    [beside, Some(PathBuf::from("data/models"))]
        .into_iter()
        .flatten()
        .find(|dir| dir.is_dir())
}

/// One model as the .glb files carry it: triangle-list corners.
#[derive(Debug)]
struct Model {
    key: String,
    positions: Vec<[f32; 3]>,
    normals: Option<Vec<[f32; 3]>>,
    colors: Option<Vec<[f32; 4]>>,
    uvs: Option<Vec<[f32; 2]>>,
    group: Option<String>,
    code_hash: Option<String>,
}

impl Model {
    fn into_mesh(self) -> Mesh {
        let count = self.positions.len();
        let mut mesh = Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::default(),
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.positions)
        .with_inserted_attribute(
            Mesh::ATTRIBUTE_COLOR,
            self.colors.unwrap_or_else(|| vec![[1.; 4]; count]),
        );
        if let Some(uvs) = self.uvs {
            mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uvs);
        }
        match self.normals {
            Some(normals) => mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, normals),
            None => mesh.compute_flat_normals(),
        }
        mesh
    }

    /// The corners of a code-built mesh, or why it can't make the round trip.
    fn from_mesh(key: String, mesh: &Mesh) -> Result<Model, String> {
        if mesh.primitive_topology() != PrimitiveTopology::TriangleList {
            return Err(format!("{:?} topology", mesh.primitive_topology()));
        }
        let known = [
            Mesh::ATTRIBUTE_POSITION.id,
            Mesh::ATTRIBUTE_NORMAL.id,
            Mesh::ATTRIBUTE_COLOR.id,
            Mesh::ATTRIBUTE_UV_0.id,
        ];
        if let Some((extra, _)) = mesh.attributes().find(|(a, _)| !known.contains(&a.id)) {
            return Err(format!(
                "the {} attribute, which Blender doesn't carry",
                extra.name
            ));
        }
        let order: Vec<usize> = match mesh.indices() {
            Some(Indices::U16(i)) => i.iter().map(|&i| i as usize).collect(),
            Some(Indices::U32(i)) => i.iter().map(|&i| i as usize).collect(),
            None => (0..mesh.count_vertices()).collect(),
        };
        let pick =
            |values: Option<&VertexAttributeValues>| -> Result<Option<Vec<Vec<f32>>>, String> {
                let Some(values) = values else {
                    return Ok(None);
                };
                let rows: Vec<Vec<f32>> = match values {
                    VertexAttributeValues::Float32x2(v) => v.iter().map(|x| x.to_vec()).collect(),
                    VertexAttributeValues::Float32x3(v) => v.iter().map(|x| x.to_vec()).collect(),
                    VertexAttributeValues::Float32x4(v) => v.iter().map(|x| x.to_vec()).collect(),
                    other => {
                        return Err(format!(
                            "{:?} values",
                            bevy::mesh::VertexFormat::from(other)
                        ));
                    }
                };
                Ok(Some(order.iter().map(|&i| rows[i].clone()).collect()))
            };
        let positions = pick(mesh.attribute(Mesh::ATTRIBUTE_POSITION))?
            .ok_or("no positions")?
            .into_iter()
            .map(|p| [p[0], p[1], p[2]])
            .collect();
        let normals = pick(mesh.attribute(Mesh::ATTRIBUTE_NORMAL))?
            .map(|n| n.into_iter().map(|n| [n[0], n[1], n[2]]).collect());
        let colors = pick(mesh.attribute(Mesh::ATTRIBUTE_COLOR))?.map(|c| {
            c.into_iter()
                .map(|c| [c[0], c[1], c[2], c.get(3).copied().unwrap_or(1.)])
                .collect()
        });
        let uvs = pick(mesh.attribute(Mesh::ATTRIBUTE_UV_0))?
            .map(|t| t.into_iter().map(|t| [t[0], t[1]]).collect());
        Ok(Model {
            key,
            positions,
            normals,
            colors,
            uvs,
            group: None,
            code_hash: Some(code_hash(mesh)),
        })
    }
}

/// FNV-1a over the mesh's attribute bytes: stable from build to build, unlike std's hasher.
fn code_hash(mesh: &Mesh) -> String {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    let mut eat = |bytes: &[u8]| {
        for b in bytes {
            h ^= u64::from(*b);
            h = h.wrapping_mul(0x0100_0000_01b3);
        }
    };
    for attribute in [
        Mesh::ATTRIBUTE_POSITION,
        Mesh::ATTRIBUTE_NORMAL,
        Mesh::ATTRIBUTE_COLOR,
        Mesh::ATTRIBUTE_UV_0,
    ] {
        if let Some(values) = mesh.attribute(attribute) {
            eat(values.get_bytes());
        }
        eat(b"|");
    }
    if let Some(indices) = mesh.indices() {
        for i in indices.iter() {
            eat(&(i as u32).to_le_bytes());
        }
    }
    format!("{h:016x}")
}

/// Runs `--export-models` or `--list-models` if one was asked for. True when one ran, so the
/// game shouldn't start.
pub(crate) fn export_from_args() -> bool {
    if std::env::args().any(|a| a == "--list-models") {
        list();
        return true;
    }
    let mut args = std::env::args().skip(1);
    let Some(_) = args.by_ref().find(|a| a == "--export-models") else {
        return false;
    };
    let dir = PathBuf::from(args.next().unwrap_or_else(|| "work/models".into()));
    if let Err(error) = export(&dir) {
        eprintln!("--export-models: {error}");
        std::process::exit(1);
    }
    true
}

/// Models one group of the catalogue asks for, as `code` builds them.
pub(crate) struct Shelf {
    models: Vec<(Library, String, Model)>,
    keys: HashSet<String>,
    skipped: Vec<String>,
}

impl Shelf {
    /// Records every model `code` asks [`authored`] for under `group` in `library`.
    pub(crate) fn group(&mut self, library: Library, group: &str, code: impl FnOnce()) {
        CAPTURE.with_borrow_mut(|c| *c = Some(Vec::new()));
        code();
        let captured = CAPTURE.with_borrow_mut(Option::take).unwrap_or_default();
        for (key, mesh) in captured {
            if !self.keys.insert(key.clone()) {
                continue;
            }
            match Model::from_mesh(key.clone(), &mesh) {
                Ok(mut model) => {
                    model.group = Some(group.to_owned());
                    self.models.push((library, group.to_owned(), model));
                }
                Err(why) => self.skipped.push(format!("{key}: {why}")),
            }
        }
    }
}

/// What the game draws from the Blender files instead of code, and anything amiss there.
fn list() {
    let mut shelf = Shelf {
        models: Vec::new(),
        keys: HashSet::new(),
        skipped: Vec::new(),
    };
    catalogue::fill(&mut shelf);
    let code: HashMap<&str, &Model> = shelf
        .models
        .iter()
        .map(|(_, _, m)| (m.key.as_str(), m))
        .collect();
    let Some(dir) = folder() else {
        println!("No data/models folder: every model is built in code");
        return;
    };
    let mut keys: Vec<&String> = library().keys().collect();
    keys.sort();
    println!(
        "{} of {} models are drawn from {}:",
        keys.len(),
        code.len(),
        dir.display()
    );
    for key in keys {
        let edited = &library()[key];
        let triangles = edited.mesh.count_vertices() / 3;
        let note = match code.get(key.as_str()) {
            None => "  NOT A MODEL THE GAME ASKS FOR (renamed key?)",
            Some(m) if edited.code_hash.is_some() && m.code_hash != edited.code_hash => {
                "  code changed since this was edited"
            }
            Some(_) => "",
        };
        println!("  {key} ({triangles} triangles){note}");
    }
}

fn export(dir: &std::path::Path) -> Result<(), String> {
    let mut shelf = Shelf {
        models: Vec::new(),
        keys: HashSet::new(),
        skipped: Vec::new(),
    };
    catalogue::fill(&mut shelf);
    std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    for library in Library::ALL {
        let models: Vec<&Model> = shelf
            .models
            .iter()
            .filter(|(l, _, _)| *l == library)
            .map(|(_, _, m)| m)
            .collect();
        let path = dir.join(format!("{}.glb", library.stem()));
        std::fs::write(&path, glb::write(&models))
            .map_err(|e| format!("{}: {e}", path.display()))?;
        let triangles: usize = models.iter().map(|m| m.positions.len() / 3).sum();
        println!(
            "{}: {} models, {triangles} triangles",
            path.display(),
            models.len()
        );
    }
    for skipped in &shelf.skipped {
        println!("not exported, {skipped}");
    }
    Ok(())
}

/// [`authored`] for a model drawn with a tiled weathering texture: an edited model gets its
/// UVs projected afresh from its own faces, as the code-built ones do, so new geometry tiles
/// like the old.
pub(crate) fn weathered(key: &str, repeat: f32, code: impl FnOnce() -> Mesh) -> Mesh {
    let edited = !CAPTURE.with_borrow(Option::is_some) && library().contains_key(key);
    let mut mesh = authored(key, code);
    if edited {
        crate::surfaces::weather(&mut mesh, repeat);
    }
    mesh
}

/// The key word for a building's state: standing or knocked down.
pub(crate) fn intact(live: bool) -> &'static str {
    if live { "intact" } else { "wrecked" }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn attr<'a>(mesh: &'a Mesh, id: bevy::mesh::MeshVertexAttribute) -> &'a VertexAttributeValues {
        mesh.attribute(id).expect("attribute present")
    }

    #[test]
    fn a_code_model_survives_the_file_round_trip() {
        let mesh = crate::fleet_models::gun(shipvivor_encounter::EnemyClass::Cruiser, 2);
        let model = Model::from_mesh("fleet/gun/Cruiser/2".into(), &mesh).unwrap();
        let bytes = glb::write(&[&model]);
        let back = glb::read(&bytes).unwrap();
        assert_eq!(back.len(), 1);
        assert_eq!(back[0].key, "fleet/gun/Cruiser/2");
        assert_eq!(
            back[0].code_hash.as_deref(),
            Some(code_hash(&mesh).as_str())
        );
        let rebuilt = back.into_iter().next().unwrap().into_mesh();
        for id in [
            Mesh::ATTRIBUTE_POSITION,
            Mesh::ATTRIBUTE_NORMAL,
            Mesh::ATTRIBUTE_COLOR,
        ] {
            assert_eq!(
                attr(&rebuilt, id.clone()).get_bytes(),
                attr(&mesh, id).get_bytes()
            );
        }
    }

    #[test]
    fn weathered_models_keep_their_uvs_through_the_file() {
        let mesh = crate::battle_view::model_shelf::sample_weathered();
        let model = Model::from_mesh("x".into(), &mesh).unwrap();
        let rebuilt = glb::read(&glb::write(&[&model]))
            .unwrap()
            .remove(0)
            .into_mesh();
        assert_eq!(
            attr(&rebuilt, Mesh::ATTRIBUTE_UV_0).get_bytes(),
            attr(&mesh, Mesh::ATTRIBUTE_UV_0).get_bytes()
        );
    }

    #[test]
    fn an_lfs_pointer_is_reported_not_parsed() {
        let pointer = b"version https://git-lfs.github.com/spec/v1\noid sha256:00\nsize 1\n";
        assert!(glb::read(pointer).unwrap_err().contains("git lfs pull"));
    }

    #[test]
    fn an_empty_library_reads_as_no_models() {
        assert!(glb::read(&glb::write(&[])).unwrap().is_empty());
    }

    #[test]
    fn the_catalogue_shelves_every_model_once() {
        let mut shelf = Shelf {
            models: Vec::new(),
            keys: HashSet::new(),
            skipped: Vec::new(),
        };
        catalogue::fill(&mut shelf);
        assert!(shelf.skipped.is_empty(), "{:?}", shelf.skipped);
        assert!(shelf.models.len() > 300, "{} models", shelf.models.len());
        assert!(CAPTURE.with_borrow(Option::is_none), "capture left on");
    }
}
