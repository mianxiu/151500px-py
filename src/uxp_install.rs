//! Embedded UXP helper panel installer & safe per-user PS.json registration.
//!
//! Adapted from 151500px-menu's safe `UxpRegistration` design:
//! - Embeds the entire UXP plugin (~10 KB) inside `1500px-export.exe`.
//! - Installs to `%APPDATA%\Adobe\UXP\Plugins\External\com.151500px.export.helper_PS`.
//! - Only merges/removes our own entry in `%APPDATA%\Adobe\UXP\PluginsInfo\v1\PS.json`
//!   (if that index file exists), preserving every other plugin intact and never
//!   writing while Photoshop is running.

use crate::photoshop_com::photoshop_process_ids;
use serde_json::{json, Map, Value};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use tempfile::NamedTempFile;

pub const PLUGIN_ID: &str = "com.151500px.export.helper";
pub const PLUGIN_DIR_NAME: &str = "com.151500px.export.helper_PS";
pub const PLUGIN_NAME: &str = "1500PX 导出助手";
pub const PLUGIN_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const HOST_MIN_VERSION: &str = "23.3.0";

const MANIFEST_JSON: &str = include_str!("../uxp/export-helper/manifest.json");
const INDEX_HTML: &str = include_str!("../uxp/export-helper/index.html");
const MAIN_JS: &str = include_str!("../uxp/export-helper/main.js");

const PLUGIN_FILES: [(&str, &str); 3] = [
    ("manifest.json", MANIFEST_JSON),
    ("index.html", INDEX_HTML),
    ("main.js", MAIN_JS),
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UxpStatus {
    pub installed: bool,
    pub matches_builtin: bool,
    pub installed_version: String,
    pub plugin_dir: PathBuf,
    pub index_state: String,
}

impl UxpStatus {
    pub fn is_ready(&self) -> bool {
        self.installed
            && self.matches_builtin
            && matches!(self.index_state.as_str(), "registered" | "directory")
    }
}

#[derive(Debug, Clone)]
pub struct UxpInstaller {
    pub plugin_dir: PathBuf,
    pub index_path: PathBuf,
}

impl Default for UxpInstaller {
    fn default() -> Self {
        let roaming = std::env::var("APPDATA")
            .ok()
            .filter(|s| !s.trim().is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(|| {
                PathBuf::from(std::env::var("USERPROFILE").unwrap_or_else(|_| ".".to_string()))
                    .join("AppData")
                    .join("Roaming")
            });
        Self::from_roaming(roaming)
    }
}

impl UxpInstaller {
    pub fn from_roaming(roaming: PathBuf) -> Self {
        let uxp_root = roaming.join("Adobe").join("UXP");
        Self {
            plugin_dir: uxp_root.join("Plugins").join("External").join(PLUGIN_DIR_NAME),
            index_path: uxp_root.join("PluginsInfo").join("v1").join("PS.json"),
        }
    }

    fn load_path_value() -> String {
        format!(r"$localPlugins\External\{PLUGIN_DIR_NAME}")
    }

    pub fn status(&self) -> UxpStatus {
        let manifest_path = self.plugin_dir.join("manifest.json");
        let installed = manifest_path.is_file();
        let installed_version = if installed {
            fs::read_to_string(&manifest_path)
                .ok()
                .and_then(|raw| serde_json::from_str::<Value>(&raw).ok())
                .and_then(|v| v.get("version").and_then(Value::as_str).map(ToString::to_string))
                .unwrap_or_default()
        } else {
            String::new()
        };
        let matches_builtin = installed
            && PLUGIN_FILES.iter().all(|(name, expected)| {
                fs::read_to_string(self.plugin_dir.join(name))
                    .map(|actual| actual == *expected)
                    .unwrap_or(false)
            });

        let index_state = match self.read_index() {
            Ok(None) => "directory".to_string(),
            Ok(Some((_, data))) => {
                let entry = data
                    .get("plugins")
                    .and_then(Value::as_array)
                    .and_then(|arr| arr.iter().find(|p| p.get("pluginId").and_then(Value::as_str) == Some(PLUGIN_ID)));
                match entry {
                    None => "missing".to_string(),
                    Some(e) if e.get("status").and_then(Value::as_str) != Some("enabled") => "disabled".to_string(),
                    Some(e)
                        if e.get("versionString").and_then(Value::as_str) != Some(PLUGIN_VERSION)
                            || e.get("path").and_then(Value::as_str) != Some(Self::load_path_value().as_str()) =>
                    {
                        "outdated".to_string()
                    }
                    Some(_) => "registered".to_string(),
                }
            }
            Err(_) => "invalid".to_string(),
        };

        UxpStatus {
            installed,
            matches_builtin,
            installed_version,
            plugin_dir: self.plugin_dir.clone(),
            index_state,
        }
    }

    pub fn install(&self) -> Result<String, String> {
        if !photoshop_process_ids().is_empty() {
            return Err("请先保存文档并关闭 Photoshop，再安装或更新 UXP 面板。".to_string());
        }
        self.install_unchecked()
    }

    pub fn uninstall(&self) -> Result<String, String> {
        if !photoshop_process_ids().is_empty() {
            return Err("请先保存文档并关闭 Photoshop，再卸载 UXP 面板。".to_string());
        }
        self.uninstall_unchecked()
    }

    fn install_unchecked(&self) -> Result<String, String> {
        // Validate the index before overwriting an existing panel.
        let index = self.read_index()?;
        fs::create_dir_all(&self.plugin_dir)
            .map_err(|e| format!("无法创建 UXP 插件目录 {}：{e}", self.plugin_dir.display()))?;
        for (name, content) in PLUGIN_FILES {
            let dest = self.plugin_dir.join(name);
            atomic_write_bytes(&dest, content.as_bytes())
                .map_err(|e| format!("写入 UXP 文件 {name} 失败：{e}"))?;
        }
        self.update_index(index, true)?;
        if !self.status().is_ready() {
            return Err("UXP 面板文件或登记信息校验失败，请刷新后重试。".to_string());
        }
        Ok(format!(
            "已安装「{PLUGIN_NAME} v{PLUGIN_VERSION}」。重新打开 Photoshop 后，在菜单栏「增效工具」中即可打开面板。"
        ))
    }

    fn uninstall_unchecked(&self) -> Result<String, String> {
        self.update_index(self.read_index()?, false)?;
        if self.plugin_dir.exists() {
            fs::remove_dir_all(&self.plugin_dir)
                .map_err(|e| format!("删除 UXP 插件目录失败：{e}"))?;
        }
        Ok(format!("已卸载「{PLUGIN_NAME}」UXP 面板。"))
    }

    fn read_index(&self) -> Result<Option<(Vec<u8>, Value)>, String> {
        let raw = match fs::read(&self.index_path) {
            Ok(b) => b,
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(err) => return Err(format!("读取 UXP 加载索引失败：{err}")),
        };
        if raw.len() > 2 * 1024 * 1024 {
            return Err("UXP 加载索引过大，未修改。".to_string());
        }
        let text = std::str::from_utf8(&raw)
            .map_err(|_| "UXP 加载索引编码无法识别，未修改。".to_string())?
            .trim_start_matches('\u{feff}');
        let data: Value = serde_json::from_str(text)
            .map_err(|_| "UXP 加载索引 JSON 格式无法识别，未修改。".to_string())?;
        let Some(plugins) = data.get("plugins").and_then(Value::as_array) else {
            return Err("UXP 加载索引缺少 plugins 列表，未修改。".to_string());
        };
        if plugins.iter().any(|p| !p.is_object()) {
            return Err("UXP 加载索引结构异常，未修改。".to_string());
        }
        Ok(Some((raw, data)))
    }

    fn update_index(&self, index: Option<(Vec<u8>, Value)>, enable: bool) -> Result<(), String> {
        let Some((original_raw, mut data)) = index else {
            // Absent PS.json stays absent so Photoshop scans External automatically.
            return Ok(());
        };
        let plugins = data
            .get_mut("plugins")
            .and_then(Value::as_array_mut)
            .ok_or_else(|| "UXP 加载索引结构异常".to_string())?;

        let existing_pos = plugins
            .iter()
            .position(|p| p.get("pluginId").and_then(Value::as_str) == Some(PLUGIN_ID));

        if enable {
            let mut entry: Map<String, Value> = existing_pos
                .and_then(|idx| plugins[idx].as_object().cloned())
                .unwrap_or_default();
            entry.insert("pluginId".to_string(), json!(PLUGIN_ID));
            entry.insert("name".to_string(), json!(PLUGIN_NAME));
            entry.insert("type".to_string(), json!("uxp"));
            entry.insert("versionString".to_string(), json!(PLUGIN_VERSION));
            entry.insert("hostMinVersion".to_string(), json!(HOST_MIN_VERSION));
            entry.insert("path".to_string(), json!(Self::load_path_value()));
            entry.insert("status".to_string(), json!("enabled"));
            if let Some(idx) = existing_pos {
                plugins[idx] = Value::Object(entry);
            } else {
                plugins.push(Value::Object(entry));
            }
        } else if let Some(idx) = existing_pos {
            plugins.remove(idx);
        } else {
            return Ok(());
        }

        let mut encoded = serde_json::to_string_pretty(&data)
            .map_err(|e| format!("序列化 UXP 索引失败：{e}"))?;
        encoded.push('\n');

        // Verify no concurrent modification occurred before atomic replace.
        let latest_raw = fs::read(&self.index_path)
            .map_err(|e| format!("复核 UXP 索引失败：{e}"))?;
        if latest_raw != original_raw {
            return Err("UXP 加载索引刚被其他程序修改，已中止覆盖，请重试。".to_string());
        }
        atomic_write_bytes(&self.index_path, encoded.as_bytes())
    }
}

fn atomic_write_bytes(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let parent = path.parent().ok_or_else(|| "无效路径".to_string())?;
    fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    let mut temp = NamedTempFile::new_in(parent).map_err(|e| e.to_string())?;
    temp.write_all(bytes).map_err(|e| e.to_string())?;
    temp.flush().map_err(|e| e.to_string())?;
    temp.persist(path).map_err(|e| e.error.to_string())?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn embedded_panel_matches_registration() {
        let manifest: Value = serde_json::from_str(MANIFEST_JSON).unwrap();
        assert_eq!(manifest["id"], PLUGIN_ID);
        assert_eq!(manifest["version"], PLUGIN_VERSION);
        assert_eq!(manifest["name"], PLUGIN_NAME);
        assert_eq!(manifest["host"]["minVersion"], HOST_MIN_VERSION);
        assert_eq!(manifest["entrypoints"][0]["type"], "panel");
    }

    #[test]
    fn import_repairs_missing_files_without_creating_an_index() {
        let dir = TempDir::new().unwrap();
        let installer = UxpInstaller::from_roaming(dir.path().to_path_buf());
        installer.install_unchecked().unwrap();
        assert!(installer.status().is_ready());
        fs::remove_file(installer.plugin_dir.join("main.js")).unwrap();
        assert!(!installer.status().is_ready());
        installer.install_unchecked().unwrap();
        assert!(installer.status().is_ready());
        assert!(!installer.index_path.exists());
    }

    #[test]
    fn invalid_index_preserves_previous_panel() {
        let dir = TempDir::new().unwrap();
        let installer = UxpInstaller::from_roaming(dir.path().to_path_buf());
        fs::create_dir_all(installer.index_path.parent().unwrap()).unwrap();
        fs::write(&installer.index_path, "{}").unwrap();
        fs::create_dir_all(&installer.plugin_dir).unwrap();
        let script = installer.plugin_dir.join("main.js");
        fs::write(&script, "previous").unwrap();
        assert!(installer.install_unchecked().is_err());
        assert_eq!(fs::read_to_string(script).unwrap(), "previous");
        assert_eq!(fs::read_to_string(&installer.index_path).unwrap(), "{}");
        assert!(!installer.plugin_dir.join("manifest.json").exists());
    }

    #[test]
    fn install_merges_ps_json_without_touching_sibling_plugins_and_uninstalls_cleanly() {
        let dir = TempDir::new().unwrap();
        let installer = UxpInstaller::from_roaming(dir.path().to_path_buf());
        fs::create_dir_all(installer.index_path.parent().unwrap()).unwrap();
        let sibling = json!({
            "plugins": [
                {
                    "pluginId": "com.15100px.menu.offline-probe",
                    "name": "151500px-menu",
                    "type": "uxp",
                    "status": "enabled",
                    "path": "$localPlugins\\External\\com.15100px.menu.offline-probe_PS"
                }
            ]
        });
        fs::write(&installer.index_path, serde_json::to_string_pretty(&sibling).unwrap()).unwrap();

        assert!(!installer.status().installed);
        installer.install_unchecked().unwrap();
        let st = installer.status();
        assert!(st.installed);
        assert!(st.matches_builtin);
        assert_eq!(st.installed_version, PLUGIN_VERSION);
        assert_eq!(st.index_state, "registered");

        // Re-import must update our registration in place, preserving the sibling.
        let mut old: Value = serde_json::from_slice(&fs::read(&installer.index_path).unwrap()).unwrap();
        old["plugins"][1]["versionString"] = json!("0.0.1");
        fs::write(&installer.index_path, serde_json::to_vec(&old).unwrap()).unwrap();
        assert!(!installer.status().is_ready());
        installer.install_unchecked().unwrap();
        assert!(installer.status().is_ready());
        let after: Value = serde_json::from_str(&fs::read_to_string(&installer.index_path).unwrap()).unwrap();
        let list = after["plugins"].as_array().unwrap();
        assert_eq!(list.len(), 2);
        assert_eq!(list[0], sibling["plugins"][0]);
        assert_eq!(list[1]["pluginId"], PLUGIN_ID);

        installer.uninstall_unchecked().unwrap();
        assert!(!installer.status().installed);
        let after_rm: Value = serde_json::from_str(&fs::read_to_string(&installer.index_path).unwrap()).unwrap();
        let list_rm = after_rm["plugins"].as_array().unwrap();
        assert_eq!(list_rm.len(), 1);
        assert_eq!(list_rm[0], sibling["plugins"][0]);
    }
}
