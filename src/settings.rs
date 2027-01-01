//! Validated, atomic storage for export preferences (100% compatible with
//! existing `%APPDATA%\151500px-export\settings.json`).
#![allow(dead_code)]

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::collections::BTreeMap;
use std::fs;
use std::io::Write;
use std::path::{Component, Path, PathBuf};
use tempfile::NamedTempFile;

pub const APP_DATA_DIR_NAME: &str = "151500px-export";
pub const EXPORT_DIR_SUFFIX: &str = "--EXPORT";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ExportSettings {
    pub srgb: bool,
    pub compress: bool,
    pub jpg: bool,
    pub tiff: bool,
    pub size: i32,
    pub padding: i32,
    pub close_document: bool,
    pub shrink_source: bool,
    pub permissive: bool,
    pub traverse: bool,
    pub destination: String,
    pub folder: String,
    pub open_folder: bool,
    pub sharpen: i32,
    pub jpeg_quality: i32,
    pub resize_mode: String,
    pub scale_percent: f64,
    pub resize_fit: String,
    pub resize_axis: String,
    pub dimension: f64,
    pub height: f64,
    pub dimension_unit: String,
    pub resolution: f64,
    pub resolution_unit: String,
    pub dont_enlarge: bool,
    pub resample: String,
    #[serde(default)]
    pub allow_ps_restart: bool,
    #[serde(default = "default_resume_after_exit")]
    pub resume_after_ps_exit: bool,
    #[serde(default = "default_restart_every_n")]
    pub restart_every_n: i32,
    #[serde(default = "default_auto_restart_on_issue")]
    pub auto_restart_on_issue: bool,
}

fn default_resume_after_exit() -> bool {
    true
}

fn default_restart_every_n() -> i32 {
    25
}

fn default_auto_restart_on_issue() -> bool {
    true
}

impl Default for ExportSettings {
    fn default() -> Self {
        Self {
            srgb: true,
            compress: true,
            jpg: true,
            tiff: true,
            size: 1500,
            padding: 10,
            close_document: true,
            shrink_source: false,
            permissive: false,
            traverse: false,
            destination: "source".to_string(),
            folder: String::new(),
            open_folder: true,
            sharpen: 0,
            jpeg_quality: 12,
            resize_mode: "legacy".to_string(),
            scale_percent: 100.0,
            resize_fit: "fit".to_string(),
            resize_axis: "long_edge".to_string(),
            dimension: 1920.0,
            height: 1920.0,
            dimension_unit: "pixels".to_string(),
            resolution: 300.0,
            resolution_unit: "ppi".to_string(),
            dont_enlarge: true,
            resample: "bicubic_sharper".to_string(),
            allow_ps_restart: false,
            resume_after_ps_exit: default_resume_after_exit(),
            restart_every_n: 25,
            auto_restart_on_issue: true,
        }
    }
}

impl ExportSettings {
    pub fn normalize(mut self) -> Self {
        let d = Self::default();
        if !(1500..=10000).contains(&self.size) {
            self.size = d.size;
        }
        if !(0..=200).contains(&self.padding) {
            self.padding = d.padding;
        }
        if !(0..=3).contains(&self.sharpen) {
            self.sharpen = d.sharpen;
        }
        if !self.scale_percent.is_finite() || !(0.01..=1000.0).contains(&self.scale_percent) {
            self.scale_percent = d.scale_percent;
        }
        if !self.dimension.is_finite() || !(0.01..=300000.0).contains(&self.dimension) {
            self.dimension = d.dimension;
        }
        if !self.height.is_finite() || !(0.01..=300000.0).contains(&self.height) {
            self.height = d.height;
        }
        if !self.resolution.is_finite() || !(1.0..=12000.0).contains(&self.resolution) {
            self.resolution = d.resolution;
        }
        if !matches!(self.resize_mode.as_str(), "legacy" | "scale" | "resize") {
            self.resize_mode = d.resize_mode;
        }
        if !matches!(self.resize_fit.as_str(), "fit" | "fill") {
            self.resize_fit = d.resize_fit;
        }
        if !matches!(self.resize_axis.as_str(), "long_edge" | "short_edge" | "width_height") {
            self.resize_axis = d.resize_axis;
        }
        if !matches!(self.dimension_unit.as_str(), "pixels" | "inches" | "cm") {
            self.dimension_unit = d.dimension_unit;
        }
        if !matches!(self.resolution_unit.as_str(), "ppi" | "ppcm") {
            self.resolution_unit = d.resolution_unit;
        }
        if !matches!(
            self.resample.as_str(),
            "automatic" | "bicubic" | "bicubic_sharper" | "bilinear" | "nearest"
        ) {
            self.resample = d.resample;
        }
        if self.resize_fit == "fill" {
            self.resize_axis = "width_height".to_string();
        }
        if !matches!(self.destination.as_str(), "source" | "custom") {
            self.destination = "source".to_string();
        }
        if !self.jpg && !self.tiff {
            self.jpg = true;
        }
        // Application-level invariants (including legacy presets).
        self.jpeg_quality = 12;
        self.dont_enlarge = true;
        if !(0..=500).contains(&self.restart_every_n) {
            self.restart_every_n = d.restart_every_n;
        }
        self
    }

    pub fn from_json_map(map: &Map<String, Value>) -> Self {
        let mut s = Self::default();
        let get_bool = |k: &str, cur: bool| map.get(k).and_then(Value::as_bool).unwrap_or(cur);
        let get_i32 = |k: &str, cur: i32| {
            map.get(k)
                .and_then(|v| if v.is_boolean() { None } else { v.as_i64() })
                .and_then(|n| i32::try_from(n).ok())
                .unwrap_or(cur)
        };
        let get_f64 = |k: &str, cur: f64| {
            map.get(k)
                .and_then(|v| if v.is_boolean() { None } else { v.as_f64() })
                .unwrap_or(cur)
        };
        let get_str = |k: &str, cur: &str| {
            map.get(k)
                .and_then(Value::as_str)
                .map(ToString::to_string)
                .unwrap_or_else(|| cur.to_string())
        };

        s.srgb = get_bool("srgb", s.srgb);
        s.compress = get_bool("compress", s.compress);
        s.jpg = get_bool("jpg", s.jpg);
        s.tiff = get_bool("tiff", s.tiff);
        s.size = get_i32("size", s.size);
        s.padding = get_i32("padding", s.padding);
        s.close_document = get_bool("close_document", s.close_document);
        s.shrink_source = get_bool("shrink_source", s.shrink_source);
        s.permissive = get_bool("permissive", s.permissive);
        s.traverse = get_bool("traverse", s.traverse);
        s.destination = get_str("destination", &s.destination);
        s.folder = get_str("folder", &s.folder);
        s.open_folder = get_bool("open_folder", s.open_folder);
        s.sharpen = get_i32("sharpen", s.sharpen);
        s.jpeg_quality = get_i32("jpeg_quality", s.jpeg_quality);
        s.resize_mode = get_str("resize_mode", &s.resize_mode);
        if !map.contains_key("resize_mode") {
            s.resize_mode = "legacy".to_string();
        }
        s.scale_percent = get_f64("scale_percent", s.scale_percent);
        s.resize_fit = get_str("resize_fit", &s.resize_fit);
        s.resize_axis = get_str("resize_axis", &s.resize_axis);
        s.dimension = get_f64("dimension", s.dimension);
        s.height = get_f64("height", s.height);
        s.dimension_unit = get_str("dimension_unit", &s.dimension_unit);
        s.resolution = get_f64("resolution", s.resolution);
        s.resolution_unit = get_str("resolution_unit", &s.resolution_unit);
        s.dont_enlarge = get_bool("dont_enlarge", s.dont_enlarge);
        s.resample = get_str("resample", &s.resample);
        s.allow_ps_restart = get_bool("allow_ps_restart", false);
        s.resume_after_ps_exit = get_bool("resume_after_ps_exit", s.resume_after_ps_exit);
        s.restart_every_n = get_i32("restart_every_n", s.restart_every_n);
        s.auto_restart_on_issue = get_bool("auto_restart_on_issue", s.auto_restart_on_issue);
        s.normalize()
    }

    pub fn validate_for_export(&self) -> Result<(), String> {
        if !self.jpg && !self.tiff {
            return Err("请至少选择一种导出格式。".to_string());
        }
        if self.resize_mode == "legacy" && (!(1500..=10000).contains(&self.size) || !(0..=200).contains(&self.padding)) {
            return Err("请输入有效尺寸（1500–10000）和内边距（0–200）。".to_string());
        }
        Ok(())
    }
}

pub fn default_data_dir() -> PathBuf {
    if let Ok(appdata) = std::env::var("APPDATA") {
        if !appdata.trim().is_empty() {
            return PathBuf::from(appdata).join(APP_DATA_DIR_NAME);
        }
    }
    if let Ok(profile) = std::env::var("USERPROFILE") {
        if !profile.trim().is_empty() {
            return PathBuf::from(profile).join(APP_DATA_DIR_NAME);
        }
    }
    PathBuf::from(".").join(APP_DATA_DIR_NAME)
}

pub fn atomic_write_json<T: Serialize>(path: &Path, payload: &T) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("无法创建目录：{}", e))?;
        let mut temp = NamedTempFile::new_in(parent).map_err(|e| format!("无法创建临时文件：{}", e))?;
        let text = serde_json::to_string_pretty(payload).map_err(|e| format!("JSON 序列化失败：{}", e))?;
        temp.write_all(text.as_bytes()).map_err(|e| format!("写入失败：{}", e))?;
        temp.flush().map_err(|e| format!("刷新写入失败：{}", e))?;
        temp.persist(path).map_err(|e| format!("保存文件失败：{}", e.error))?;
        return Ok(());
    }
    Err("无效的保存路径".to_string())
}

#[derive(Debug, Clone)]
pub struct SettingsStore {
    pub path: PathBuf,
    pub auto_check_updates: bool,
    pub current: ExportSettings,
    pub presets: BTreeMap<String, ExportSettings>,
    pub selected: String,
    pub load_error: String,
}

#[derive(Serialize)]
struct SettingsFile<'a> {
    version: i32,
    auto_check_updates: bool,
    current: ExportSettings,
    presets: &'a BTreeMap<String, ExportSettings>,
    selected: &'a str,
    defaults_revision: i32,
}

impl SettingsStore {
    pub fn load(path: Option<PathBuf>) -> Self {
        let path = path.unwrap_or_else(|| default_data_dir().join("settings.json"));
        let mut store = Self {
            path: path.clone(),
            auto_check_updates: true,
            current: ExportSettings::default(),
            presets: BTreeMap::new(),
            selected: String::new(),
            load_error: String::new(),
        };

        let raw = match fs::read_to_string(&path) {
            Ok(text) => text,
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => return store,
            Err(err) => {
                store.load_error = err.to_string();
                return store;
            }
        };

        let parsed: Value = match serde_json::from_str(&raw) {
            Ok(v) => v,
            Err(err) => {
                store.load_error = err.to_string();
                return store;
            }
        };

        let Some(root) = parsed.as_object() else {
            store.load_error = "不支持的设置文件格式".to_string();
            return store;
        };
        if root.get("version").and_then(Value::as_i64) != Some(1) {
            store.load_error = "不支持的设置文件格式".to_string();
            return store;
        }

        if let Some(enabled) = root.get("auto_check_updates").and_then(Value::as_bool) {
            store.auto_check_updates = enabled;
        }
        if let Some(current_obj) = root.get("current").and_then(Value::as_object) {
            store.current = ExportSettings::from_json_map(current_obj);
        }
        if root.get("defaults_revision").and_then(Value::as_i64) != Some(1) {
            store.current.compress = true;
        }
        if let Some(presets_obj) = root.get("presets").and_then(Value::as_object) {
            for (name, value) in presets_obj {
                if !name.trim().is_empty() {
                    if let Some(map) = value.as_object() {
                        store.presets.insert(name.clone(), ExportSettings::from_json_map(map));
                    }
                }
            }
        }
        if let Some(selected) = root.get("selected").and_then(Value::as_str) {
            if store.presets.contains_key(selected) {
                store.selected = selected.to_string();
            }
        }
        store
    }

    pub fn save(&self) -> Result<(), String> {
        let data = SettingsFile {
            version: 1,
            auto_check_updates: self.auto_check_updates,
            current: self.current.clone().normalize(),
            presets: &self.presets,
            selected: &self.selected,
            defaults_revision: 1,
        };
        atomic_write_json(&self.path, &data)
    }
}

fn normalize_abs(path: &Path) -> PathBuf {
    let joined = if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")).join(path)
    };
    let mut out = PathBuf::new();
    for comp in joined.components() {
        match comp {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            other => out.push(other.as_os_str()),
        }
    }
    out
}

fn common_path(paths: &[PathBuf]) -> Option<PathBuf> {
    if paths.is_empty() {
        return None;
    }
    let first: Vec<_> = paths[0].components().collect();
    let mut shared = first.len();
    for path in &paths[1..] {
        let comps: Vec<_> = path.components().collect();
        let mut idx = 0;
        while idx < shared && idx < comps.len() {
            let a = comps[idx].as_os_str().to_string_lossy().to_lowercase();
            let b = first[idx].as_os_str().to_string_lossy().to_lowercase();
            if a != b {
                break;
            }
            idx += 1;
        }
        shared = idx;
    }
    if shared == 0 {
        return None;
    }
    let mut result = PathBuf::new();
    for comp in &first[..shared] {
        result.push(comp.as_os_str());
    }
    Some(result)
}

/// Keep existing folder layout when redirecting an export to a specific folder.
pub fn resolve_destinations(original: &[PathBuf], values: &ExportSettings) -> Result<Vec<PathBuf>, String> {
    if values.destination == "source" {
        return Ok(original.to_vec());
    }
    let folder_str = values.folder.trim();
    let folder = PathBuf::from(folder_str);
    if folder_str.is_empty() || !folder.is_absolute() {
        return Err("请选择一个有效的绝对路径作为输出文件夹。".to_string());
    }
    if folder.exists() && !folder.is_dir() {
        return Err("输出位置必须是文件夹。".to_string());
    }
    if original.is_empty() {
        return Ok(Vec::new());
    }
    let abs_paths: Vec<PathBuf> = original.iter().map(|p| normalize_abs(p)).collect();
    if let Some(base) = common_path(&abs_paths) {
        let mut out = Vec::with_capacity(abs_paths.len());
        for p in &abs_paths {
            let rel = p.strip_prefix(&base).unwrap_or_else(|_| Path::new(""));
            out.push(if rel.as_os_str().is_empty() {
                folder.clone()
            } else {
                folder.join(rel)
            });
        }
        Ok(out)
    } else {
        // Different drives: preserve drive letter in layout.
        let mut out = Vec::with_capacity(abs_paths.len());
        for p in &abs_paths {
            let mut sub = folder.clone();
            for comp in p.components() {
                match comp {
                    Component::Prefix(prefix) => {
                        let drive = prefix
                            .as_os_str()
                            .to_string_lossy()
                            .trim_end_matches(':')
                            .to_string();
                        if !drive.is_empty() {
                            sub.push(drive);
                        }
                    }
                    Component::RootDir => {}
                    other => sub.push(other.as_os_str()),
                }
            }
            out.push(sub);
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn restart_requires_opt_in_even_for_old_defaults() {
        let mut old = serde_json::json!({"restart_every_n":25,"auto_restart_on_issue":true});
        assert!(!ExportSettings::from_json_map(old.as_object().unwrap()).allow_ps_restart);
        assert!(ExportSettings::from_json_map(old.as_object().unwrap()).resume_after_ps_exit);
        old["resume_after_ps_exit"] = Value::Bool(false);
        old["allow_ps_restart"] = Value::Bool(true);
        assert!(ExportSettings::from_json_map(old.as_object().unwrap()).allow_ps_restart);
        assert!(!ExportSettings::from_json_map(old.as_object().unwrap()).resume_after_ps_exit);
    }

    #[test]
    fn corrupt_and_legacy_migration() {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("settings.json");
        fs::write(&path, "invalid json").unwrap();
        let store = SettingsStore::load(Some(path.clone()));
        assert_eq!(store.current, ExportSettings::default());
        assert!(!store.load_error.is_empty());

        fs::write(&path, r#"{"version":1,"current":{"compress":false}}"#).unwrap();
        let store = SettingsStore::load(Some(path.clone()));
        assert!(store.current.compress);
        assert_eq!(store.current.resize_mode, "legacy");
        let mut edited = store;
        assert!(edited.auto_check_updates);
        edited.auto_check_updates = false;
        edited.current.compress = false;
        edited.save().unwrap();
        let reloaded = SettingsStore::load(Some(path));
        assert!(!reloaded.current.compress);
        assert!(!reloaded.auto_check_updates);
    }

    #[test]
    fn destination_redirect_preserves_hierarchy_and_rejects_relative() {
        let dir = TempDir::new().unwrap();
        let root = dir.path();
        let orig = vec![root.join("export"), root.join("export").join("child")];
        let mut values = ExportSettings::default();
        values.destination = "custom".to_string();
        values.folder = root.join("out").to_string_lossy().to_string();
        let resolved = resolve_destinations(&orig, &values).unwrap();
        assert_eq!(resolved, vec![root.join("out"), root.join("out").join("child")]);

        values.folder = "relative".to_string();
        assert!(resolve_destinations(&orig, &values).is_err());
    }
}
