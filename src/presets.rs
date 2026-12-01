//! Test mode's kept ships: a ship built in the test yard saved to one of a few numbered
//! slots, to be fitted out again in any test yard later. Each slot is a JSON file,
//! `preset-<n>.json`, in `presets` in the settings folder, or in the folder
//! `SHIPVIVOR_PRESET_DIR` names. A slot written by a build whose ship has changed shape
//! reads as unreadable rather than wrong, and saving over it mends it.
use serde::{Deserialize, Serialize};
use shipvivor_campaign::Preset;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

/// The slots the test yard offers.
pub const SLOTS: usize = 6;

/// A slot as the test yard lists it.
pub enum Slot {
    Empty,
    Kept {
        /// Her class, sections, turrets and what she cost, in a line.
        summary: String,
        /// Seconds since 1970 when she was saved.
        saved_at: u64,
    },
    /// A file is there and does not read as a ship.
    Unreadable,
}

#[derive(Serialize, Deserialize)]
struct Kept {
    saved_at: u64,
    preset: Preset,
}

fn folder() -> Option<PathBuf> {
    // Tests keep their ships apart from the player's.
    if cfg!(test) {
        let run = format!("shipvivor-presets-{}", std::process::id());
        return Some(std::env::temp_dir().join(run));
    }
    if let Some(path) = std::env::var_os("SHIPVIVOR_PRESET_DIR") {
        return Some(path.into());
    }
    crate::ensign::settings_folder().map(|folder| folder.join("presets"))
}

fn file(slot: usize) -> Option<PathBuf> {
    (slot < SLOTS)
        .then(folder)
        .flatten()
        .map(|folder| folder.join(format!("preset-{}.json", slot + 1)))
}

fn read(slot: usize) -> Option<Result<Kept, ()>> {
    let text = std::fs::read_to_string(file(slot)?).ok()?;
    Some(serde_json::from_str(&text).map_err(|_| ()))
}

/// Keep `preset` in `slot`, over whatever was there.
pub fn save(slot: usize, preset: &Preset) -> std::io::Result<()> {
    let path = file(slot).ok_or_else(|| std::io::Error::other("no preset folder"))?;
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let kept = Kept {
        saved_at: SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_secs()),
        preset: preset.clone(),
    };
    let json = serde_json::to_string_pretty(&kept).map_err(std::io::Error::other)?;
    let partial = path.with_extension("json.partial");
    std::fs::write(&partial, json)?;
    std::fs::rename(&partial, path)
}

/// The ship kept in `slot`, if one reads there.
pub fn load(slot: usize) -> Option<Preset> {
    read(slot)?.ok().map(|kept| kept.preset)
}

/// Every slot, in order.
pub fn shelf() -> Vec<Slot> {
    (0..SLOTS)
        .map(|slot| match read(slot) {
            None => Slot::Empty,
            Some(Err(())) => Slot::Unreadable,
            Some(Ok(kept)) => Slot::Kept {
                summary: summary(&kept.preset),
                saved_at: kept.saved_at,
            },
        })
        .collect()
}

/// "Light cruiser, 6 sections, 3 turrets to 8″, 62 pts".
pub fn summary(preset: &Preset) -> String {
    let turrets = match (preset.turrets(), preset.bore()) {
        (0, _) | (_, None) => "no turrets".to_string(),
        (1, Some(bore)) => format!("1 turret of {bore}″"),
        (n, Some(bore)) => format!("{n} turrets to {bore}″"),
    };
    format!(
        "{}, {} sections, {turrets}, {} pts",
        preset.class_name(),
        preset.sections(),
        preset.spent
    )
}

/// How long ago a slot was saved, roughly: "5 min ago".
pub fn age(saved_at: u64) -> String {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let secs = now.saturating_sub(saved_at);
    match secs {
        0..60 => "just now".to_string(),
        60..3600 => format!("{} min ago", secs / 60),
        3600..86400 => format!("{} h ago", secs / 3600),
        _ => format!("{} days ago", secs / 86400),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use shipvivor_campaign::{Grade, Run, Stage};

    #[test]
    fn a_preset_survives_its_json_file() {
        let run = Run::exercise(Stage::BastionCut, Grade::Tough, 7, 36);
        let preset = run.preset();
        let json = serde_json::to_string(&Kept {
            saved_at: 1,
            preset: preset.clone(),
        })
        .expect("a preset writes");
        let back: Kept = serde_json::from_str(&json).expect("and reads back");
        assert_eq!(back.preset.design.sheet(), preset.design.sheet());
        assert_eq!(back.preset.fittings, preset.fittings);
        assert_eq!(summary(&back.preset), summary(&preset));
    }
}
