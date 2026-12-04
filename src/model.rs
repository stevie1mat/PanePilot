use crate::command::Rect;
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::PathBuf,
};
#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub place_new: bool,
    pub grow: bool,
    pub rearrange: bool,
    pub fill_drop: bool,
    pub split_drop: bool,
    pub preview: bool,
    pub push_resize: bool,
    pub snap_resize: bool,
    pub flash: bool,
    pub learn_usage: bool,
    pub stack_least: bool,
    pub laptop_stacks: bool,
    pub badges: bool,
    pub other_display: bool,
    pub restore_display: bool,
    pub spots_enabled: bool,
    pub gap: f64,
    pub layout: String,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            place_new: true,
            grow: true,
            rearrange: true,
            fill_drop: true,
            split_drop: true,
            preview: true,
            push_resize: true,
            snap_resize: true,
            flash: false,
            learn_usage: true,
            stack_least: true,
            laptop_stacks: false,
            badges: true,
            other_display: false,
            restore_display: true,
            spots_enabled: true,
            gap: 8.,
            layout: "adaptive".into(),
        }
    }
}
#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct Frame {
    pub id: usize,
    pub app: String,
    pub title: String,
    pub rect: Rect,
}
#[derive(Clone, Serialize, Deserialize, Default)]
pub struct Usage {
    pub seconds: u64,
    pub activations: u64,
    pub clicks: u64,
    pub keys: u64,
    pub scrolls: u64,
}
#[derive(Clone, Serialize, Deserialize)]
pub struct Spot {
    pub app: String,
    pub ordinal: usize,
    pub displays: String,
    pub rect: Rect,
    pub enabled: bool,
}
#[derive(Clone, Serialize, Deserialize, Default)]
pub struct Minimum {
    pub w: f64,
    pub h: f64,
}
/// A manual placement that has not been turned into a spot yet.
#[derive(Clone, Serialize, Deserialize)]
pub struct Candidate {
    pub displays: String,
    pub rect: Rect,
    pub count: u32,
}
#[derive(Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Store {
    pub settings: Settings,
    pub locked: BTreeSet<String>,
    pub spots: Vec<Spot>,
    pub earlier_spots: Vec<Spot>,
    pub usage: BTreeMap<String, BTreeMap<String, Usage>>,
    pub minimum: BTreeMap<String, Minimum>,
    pub preferred: BTreeMap<String, Minimum>,
    pub candidates: BTreeMap<String, Candidate>,
    pub declined: BTreeSet<String>,
    pub original: Vec<Frame>,
    pub layouts: BTreeMap<String, Vec<Frame>>,
    pub monitor_layouts: BTreeMap<String, Vec<Frame>>,
    pub merged: BTreeMap<String, usize>,
    pub actions: u64,
    pub overridden: u64,
}
pub fn directory() -> PathBuf {
    PathBuf::from(std::env::var("HOME").unwrap_or_default())
        .join("Library/Application Support/Windowcraft")
}
impl Store {
    pub fn load() -> Self {
        let dir = directory();
        let old = dir.join("windowcraft.log");
        let new = dir.join("panepilot.log");
        if old.exists() && !new.exists() {
            let _ = std::fs::rename(old, new);
        }

        std::fs::read(directory().join("state.json"))
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default()
    }
    pub fn save(&self) -> Result<(), String> {
        let path = directory();
        std::fs::create_dir_all(&path).map_err(|e| e.to_string())?;
        let bytes = serde_json::to_vec_pretty(self).map_err(|e| e.to_string())?;
        std::fs::write(path.join("state.tmp"), bytes).map_err(|e| e.to_string())?;
        std::fs::rename(path.join("state.tmp"), path.join("state.json")).map_err(|e| e.to_string())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn configuration_roundtrip() {
        let mut s = Store::default();
        s.locked.insert("Finder".into());
        s.spots.push(Spot {
            app: "Finder".into(),
            ordinal: 0,
            displays: "test".into(),
            rect: Rect {
                x: -100.,
                y: 25.,
                w: 600.,
                h: 400.,
            },
            enabled: true,
        });
        let bytes = serde_json::to_vec(&s).unwrap();
        let result: Store = serde_json::from_slice(&bytes).unwrap();
        assert!(result.locked.contains("Finder"));
        assert_eq!(result.spots[0].rect.x, -100.);
        assert!(result.settings.push_resize);
    }
}
