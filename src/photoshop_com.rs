//! Windows Photoshop COM discovery, per-user HKCU default switching,
//! process/UIPI integrity inspection, and minimal IDispatch COM client.

use crate::settings::{atomic_write_json, default_data_dir};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

pub const ALIAS: &str = "Photoshop.Application";
pub const USER_ALIAS: &str = r"Software\Classes\Photoshop.Application";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PhotoshopInstall {
    pub id: Option<String>,
    pub clsid: Option<String>,
    pub name: String,
    pub path: String,
    pub version: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ComStatus {
    pub versions: Vec<PhotoshopInstall>,
    pub default: Option<PhotoshopInstall>,
    pub can_restore: bool,
    pub pending_recovery: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IntegrityInfo {
    pub pid: u32,
    pub rid: Option<u32>,
    pub level: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunningPhotoshop {
    pub pid: u32,
    pub path: String,
    pub name: String,
    pub version: String,
    pub id: Option<String>,
    pub clsid: Option<String>,
    pub integrity: IntegrityInfo,
    pub integrity_mismatch: bool,
    pub integrity_message: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedTarget {
    pub prog_id: String,
    pub suffix: Option<String>,
    pub name: String,
    pub version: String,
    pub path: String,
    pub running: bool,
    pub differs_from_default: bool,
    pub default_label: Option<String>,
}

#[derive(Debug, Clone)]
pub struct ConnectionReport {
    pub ok: bool,
    pub connected: bool,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UserComState {
    pub root: bool,
    #[serde(rename = "CLSID")]
    pub clsid: (bool, Option<String>),
    #[serde(rename = "CurVer")]
    pub cur_ver: (bool, Option<String>),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct ComBackupRecord {
    original: UserComState,
    #[serde(default)]
    pending: bool,
}

pub fn version_tuple(value: &str) -> (u32, u32, u32) {
    let trimmed = value.trim();
    let parts: Vec<&str> = trimmed.split('.').collect();
    if !(2..=4).contains(&parts.len()) || !parts.iter().all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit())) {
        return (0, 0, 0);
    }
    let p0 = parts[0].parse().unwrap_or(0);
    let p1 = parts.get(1).and_then(|s| s.parse().ok()).unwrap_or(0);
    let p2 = parts.get(2).and_then(|s| s.parse().ok()).unwrap_or(0);
    (p0, p1, p2)
}

pub fn prog_id_suffix(prog_id: &str) -> Option<String> {
    let trimmed = prog_id.trim();
    let prefix = "photoshop.application.";
    if trimmed.len() > prefix.len() && trimmed[..prefix.len()].eq_ignore_ascii_case(prefix) {
        let rest = &trimmed[prefix.len()..];
        if !rest.is_empty() && rest.chars().all(|c| c.is_ascii_digit()) {
            return Some(rest.to_string());
        }
    }
    None
}

pub fn format_label(name: &str, version: &str) -> String {
    let n = if name.trim().is_empty() { "Photoshop" } else { name };
    if version.trim().is_empty() {
        n.to_string()
    } else {
        format!("{n} ({version})")
    }
}

pub fn format_install_label(item: Option<&PhotoshopInstall>) -> String {
    match item {
        Some(it) => format_label(&it.name, &it.version),
        None => "未检测到".to_string(),
    }
}

pub fn integrity_name(rid: Option<u32>) -> &'static str {
    let Some(v) = rid else {
        return "unknown";
    };
    if v >= 0x4000 {
        "system"
    } else if v >= 0x3000 {
        "high"
    } else if v >= 0x2100 {
        "medium-plus"
    } else if v >= 0x2000 {
        "medium"
    } else if v >= 0x1000 {
        "low"
    } else {
        "untrusted"
    }
}

fn integrity_label(level: &str) -> &str {
    match level {
        "untrusted" => "不受信任",
        "low" => "低权限",
        "medium" => "普通权限",
        "medium-plus" => "普通+权限",
        "high" => "管理员权限",
        "system" => "系统权限",
        "access-denied" => "更高权限（管理员）",
        _ => "未知权限",
    }
}

pub fn compare_integrity(app_info: &IntegrityInfo, ps_info: &IntegrityInfo) -> (bool, String) {
    if ps_info.level == "access-denied" {
        return (
            true,
            "Photoshop 正在以管理员权限运行，当前导出工具为普通权限，Windows COM 无法连接。请以普通权限重启 Photoshop，或以管理员身份运行本程序。".to_string(),
        );
    }
    if let (Some(app_rid), Some(ps_rid)) = (app_info.rid, ps_info.rid) {
        if app_rid < ps_rid {
            return (
                true,
                format!(
                    "Photoshop 权限（{}）高于当前导出工具（{}），Windows COM 无法连接。请以普通权限重启 Photoshop，或以管理员身份运行本程序。",
                    integrity_label(&ps_info.level),
                    integrity_label(&app_info.level)
                ),
            );
        }
        if app_rid > ps_rid {
            return (
                true,
                "当前导出工具为管理员权限，而运行中的 Photoshop 为普通权限，COM 实例隔离可能导致连接失败或重复启动。建议两者使用相同权限（推荐均为普通权限）。".to_string(),
            );
        }
    }
    (false, String::new())
}

pub fn normalize_guid(raw: &str) -> Option<String> {
    let s = raw.trim();
    let inner = s.strip_prefix('{').and_then(|x| x.strip_suffix('}')).unwrap_or(s);
    let parts: Vec<&str> = inner.split('-').collect();
    if parts.len() != 5 {
        return None;
    }
    let expected_lens = [8, 4, 4, 4, 12];
    for (part, len) in parts.iter().zip(expected_lens.iter()) {
        if part.len() != *len || !part.chars().all(|c| c.is_ascii_hexdigit()) {
            return None;
        }
    }
    Some(format!("{{{}}}", inner.to_ascii_lowercase()))
}

pub fn parse_command_exe(command: &str) -> Option<String> {
    let trimmed = command.trim();
    if let Some(rest) = trimmed.strip_prefix('"') {
        let end = rest.find('"')?;
        let candidate = &rest[..end];
        if candidate.to_ascii_lowercase().ends_with(".exe") {
            return Some(candidate.to_string());
        }
        return None;
    }
    let lower = trimmed.to_ascii_lowercase();
    let idx = lower.find(".exe")?;
    let end = idx + 4;
    if end == trimmed.len() || trimmed.as_bytes()[end].is_ascii_whitespace() {
        return Some(trimmed[..end].to_string());
    }
    None
}

pub fn merge_installations(
    registered: &[PhotoshopInstall],
    discovered_paths: &[PathBuf],
    version_reader: &dyn Fn(&Path) -> String,
) -> Vec<PhotoshopInstall> {
    let mut map: BTreeMap<String, PhotoshopInstall> = BTreeMap::new();
    for item in registered.iter().rev() {
        map.insert(item.path.to_lowercase(), item.clone());
    }
    for candidate in discovered_paths {
        let resolved = fs::canonicalize(candidate).unwrap_or_else(|_| candidate.clone());
        let cleaned = strip_verbatim_prefix(&resolved);
        if !cleaned.is_file() {
            continue;
        }
        let path_str = cleaned.to_string_lossy().to_string();
        let key = path_str.to_lowercase();
        if !map.contains_key(&key) {
            let name = cleaned
                .parent()
                .and_then(|p| p.file_name())
                .and_then(|n| n.to_str())
                .unwrap_or("Photoshop")
                .to_string();
            map.insert(
                key,
                PhotoshopInstall {
                    id: None,
                    clsid: None,
                    name,
                    path: path_str,
                    version: version_reader(&cleaned),
                },
            );
        }
    }
    let mut items: Vec<PhotoshopInstall> = map.into_values().collect();
    items.sort_by(|a, b| {
        version_tuple(&b.version)
            .cmp(&version_tuple(&a.version))
            .then_with(|| b.id.cmp(&a.id))
    });
    items
}

fn strip_verbatim_prefix(path: &Path) -> PathBuf {
    let s = path.to_string_lossy();
    if let Some(rest) = s.strip_prefix(r"\\?\") {
        PathBuf::from(rest)
    } else {
        path.to_path_buf()
    }
}

pub fn resolve_target_from_snapshot(
    status: &ComStatus,
    running: &[RunningPhotoshop],
    prefer_running: bool,
) -> Result<ResolvedTarget, String> {
    let same_path = |a: &str, b: &str| !a.is_empty() && !b.is_empty() && a.eq_ignore_ascii_case(b);
    let default_item = status.default.as_ref();

    if prefer_running && !running.is_empty() {
        if running.len() == 1 {
            let inst = &running[0];
            if inst.integrity_mismatch {
                return Err(inst.integrity_message.clone());
            }
            let mut prog_id = inst.id.clone();
            if prog_id.is_none() {
                if let Some(def) = default_item {
                    if same_path(&def.path, &inst.path) {
                        prog_id = def.id.clone().or_else(|| Some(ALIAS.to_string()));
                    }
                }
            }
            let Some(prog_id) = prog_id else {
                return Err(format!(
                    "当前运行中的 {} 未注册 COM 接口，无法连接。请在右侧切换并启动已注册 COM 的 Photoshop 版本。",
                    format_label(&inst.name, &inst.version)
                ));
            };
            let differs = default_item
                .map(|d| !inst.path.is_empty() && !same_path(&d.path, &inst.path))
                .unwrap_or(false);
            return Ok(ResolvedTarget {
                suffix: prog_id_suffix(&prog_id),
                prog_id,
                name: inst.name.clone(),
                version: inst.version.clone(),
                path: inst.path.clone(),
                running: true,
                differs_from_default: differs,
                default_label: default_item.map(|d| format_label(&d.name, &d.version)),
            });
        }

        if let Some(def) = default_item {
            for inst in running {
                if same_path(&def.path, &inst.path) {
                    if inst.integrity_mismatch {
                        return Err(inst.integrity_message.clone());
                    }
                    if let Some(prog_id) = inst.id.clone().or_else(|| def.id.clone()) {
                        return Ok(ResolvedTarget {
                            suffix: prog_id_suffix(&prog_id),
                            prog_id,
                            name: inst.name.clone(),
                            version: inst.version.clone(),
                            path: inst.path.clone(),
                            running: true,
                            differs_from_default: false,
                            default_label: Some(format_label(&def.name, &def.version)),
                        });
                    }
                }
            }
        }
        let names = running
            .iter()
            .map(|r| format_label(&r.name, &r.version))
            .collect::<Vec<_>>()
            .join("、");
        return Err(format!(
            "检测到多个 Photoshop 同时运行（{names}），请仅保留一个目标版本或将目标版本设为默认后再试。"
        ));
    }

    if let Some(def) = default_item {
        if let Some(prog_id) = &def.id {
            return Ok(ResolvedTarget {
                suffix: prog_id_suffix(prog_id),
                prog_id: prog_id.clone(),
                name: def.name.clone(),
                version: def.version.clone(),
                path: def.path.clone(),
                running: false,
                differs_from_default: false,
                default_label: Some(format_label(&def.name, &def.version)),
            });
        }
    }

    if let Some(chosen) = status.versions.iter().find(|v| v.id.is_some()) {
        let prog_id = chosen.id.clone().unwrap();
        return Ok(ResolvedTarget {
            suffix: prog_id_suffix(&prog_id),
            prog_id,
            name: chosen.name.clone(),
            version: chosen.version.clone(),
            path: chosen.path.clone(),
            running: false,
            differs_from_default: false,
            default_label: default_item.map(|d| format_label(&d.name, &d.version)),
        });
    }

    Err("未检测到已注册 COM 的 Photoshop，请确认 Photoshop 已正确安装。".to_string())
}

#[derive(Debug, Clone)]
pub struct PhotoshopComDefault {
    pub backup: PathBuf,
}

impl Default for PhotoshopComDefault {
    fn default() -> Self {
        Self::new(None)
    }
}

impl PhotoshopComDefault {
    pub fn new(runtime: Option<PathBuf>) -> Self {
        let root = runtime.unwrap_or_else(default_data_dir);
        Self {
            backup: root.join("photoshop-com-default.json"),
        }
    }

    fn load_backup(&self) -> Result<Option<ComBackupRecord>, String> {
        if !self.backup.is_file() {
            return Ok(None);
        }
        let raw = fs::read_to_string(&self.backup)
            .map_err(|_| "Photoshop COM 设置备份无法读取".to_string())?;
        let record: ComBackupRecord = serde_json::from_str(&raw)
            .map_err(|_| "Photoshop COM 设置备份无法读取".to_string())?;
        Ok(Some(record))
    }

    #[cfg(windows)]
    pub fn status(&self) -> Result<ComStatus, String> {
        win_impl::status(self)
    }

    #[cfg(not(windows))]
    pub fn status(&self) -> Result<ComStatus, String> {
        Ok(ComStatus {
            versions: Vec::new(),
            default: None,
            can_restore: false,
            pending_recovery: false,
        })
    }

    #[cfg(windows)]
    pub fn switch(&self, choice: &str) -> Result<(ComStatus, String), String> {
        win_impl::switch(self, choice)
    }

    #[cfg(not(windows))]
    pub fn switch(&self, _choice: &str) -> Result<(ComStatus, String), String> {
        Err("仅支持 Windows 平台".to_string())
    }

    #[cfg(windows)]
    pub fn restore(&self) -> Result<(ComStatus, String), String> {
        win_impl::restore(self)
    }

    #[cfg(not(windows))]
    pub fn restore(&self) -> Result<(ComStatus, String), String> {
        Err("仅支持 Windows 平台".to_string())
    }
}

#[cfg(windows)]
pub use win_impl::{
    graceful_quit_photoshop, is_current_process_elevated, memory_restart_threshold_mb,
    open_folder_in_explorer, photoshop_process_ids, process_memory_mb, relaunch_elevated,
    running_photoshop_instances, test_connection, wait_photoshop_ready, ComApp,
    SingleInstanceGuard,
};

#[cfg(windows)]
mod win_impl {
    use super::*;
    use std::ffi::OsStr;
    use std::mem::size_of;
    use std::os::windows::ffi::OsStrExt;
    use windows::core::{BSTR, GUID, HRESULT, PCWSTR, PWSTR, VARIANT};
    use windows::Win32::Foundation::{
        CloseHandle, ERROR_ALREADY_EXISTS, ERROR_FILE_NOT_FOUND, ERROR_NO_MORE_ITEMS,
        ERROR_SUCCESS, HANDLE, HLOCAL, MAX_PATH,
    };
    use windows::Win32::Security::{
        GetSidSubAuthority, GetSidSubAuthorityCount, GetTokenInformation, TokenIntegrityLevel,
        TOKEN_MANDATORY_LABEL, TOKEN_QUERY,
    };
    use windows::Win32::Storage::FileSystem::{
        GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW, VS_FIXEDFILEINFO,
    };
    use windows::Win32::System::Com::{
        CLSIDFromProgID, CoCreateInstance, CoInitializeEx, CoUninitialize, IDispatch,
        CLSCTX_LOCAL_SERVER, COINIT_APARTMENTTHREADED, DISPATCH_METHOD, DISPATCH_PROPERTYGET,
        DISPPARAMS, EXCEPINFO,
    };
    use windows::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W,
        TH32CS_SNAPPROCESS,
    };
    use windows::Win32::System::Ole::GetActiveObject;
    use windows::Win32::System::ProcessStatus::{
        K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS_EX,
    };
    use windows::Win32::System::Registry::{
        RegCloseKey, RegCreateKeyExW, RegDeleteKeyW, RegDeleteValueW, RegEnumKeyExW, RegOpenKeyExW,
        RegQueryInfoKeyW, RegQueryValueExW, RegSetValueExW, HKEY, HKEY_CLASSES_ROOT,
        HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, KEY_SET_VALUE, KEY_WOW64_32KEY,
        KEY_WOW64_64KEY, KEY_WRITE, REG_OPTION_NON_VOLATILE, REG_SZ, REG_VALUE_TYPE,
    };
    use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
    use windows::Win32::System::Threading::{
        CreateMutexW, GetCurrentProcessId, OpenProcess, OpenProcessToken,
        QueryFullProcessImageNameW, TerminateProcess, PROCESS_NAME_WIN32,
        PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_TERMINATE,
    };
    use windows::Win32::System::Variant::VariantClear;
    use windows::Win32::UI::Shell::ShellExecuteW;
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

    fn to_wide(s: &str) -> Vec<u16> {
        OsStr::new(s).encode_wide().chain(std::iter::once(0)).collect()
    }

    fn from_wide_slice(buf: &[u16]) -> String {
        let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        String::from_utf16_lossy(&buf[..len])
    }

    struct RegKey(HKEY);
    impl Drop for RegKey {
        fn drop(&mut self) {
            unsafe {
                let _ = RegCloseKey(self.0);
            }
        }
    }

    fn open_reg_key(hive: HKEY, subkey: &str, access: u32) -> Result<Option<RegKey>, String> {
        let wide = to_wide(subkey);
        let mut hkey = HKEY::default();
        let err = unsafe {
            RegOpenKeyExW(
                hive,
                PCWSTR(wide.as_ptr()),
                0,
                windows::Win32::System::Registry::REG_SAM_FLAGS(access),
                &mut hkey,
            )
        };
        if err == ERROR_FILE_NOT_FOUND {
            return Ok(None);
        }
        if err != ERROR_SUCCESS {
            return Err(format!("读取注册表失败（错误码 {}）", err.0));
        }
        Ok(Some(RegKey(hkey)))
    }

    fn query_reg_sz(key: HKEY, value_name: Option<&str>) -> Result<Option<String>, String> {
        let name_wide = value_name.map(to_wide);
        let name_ptr = match &name_wide {
            Some(w) => PCWSTR(w.as_ptr()),
            None => PCWSTR::null(),
        };
        let mut kind = REG_VALUE_TYPE::default();
        let mut byte_len: u32 = 0;
        let err = unsafe { RegQueryValueExW(key, name_ptr, None, Some(&mut kind), None, Some(&mut byte_len)) };
        if err == ERROR_FILE_NOT_FOUND {
            return Ok(None);
        }
        if err != ERROR_SUCCESS {
            return Err(format!("查询注册表值失败（错误码 {}）", err.0));
        }
        if kind != REG_SZ && kind != windows::Win32::System::Registry::REG_EXPAND_SZ {
            return Err("Photoshop COM 注册格式无法识别".to_string());
        }
        let mut buf: Vec<u16> = vec![0; (byte_len as usize / 2) + 2];
        let mut actual_len = (buf.len() * 2) as u32;
        let err = unsafe {
            RegQueryValueExW(
                key,
                name_ptr,
                None,
                Some(&mut kind),
                Some(buf.as_mut_ptr() as *mut u8),
                Some(&mut actual_len),
            )
        };
        if err != ERROR_SUCCESS {
            return Err(format!("读取注册表值失败（错误码 {}）", err.0));
        }
        Ok(Some(from_wide_slice(&buf)))
    }

    pub fn registry_default_value(hive: HKEY, path: &str) -> Result<(bool, Option<String>), String> {
        let Some(key) = open_reg_key(hive, path, KEY_READ.0)? else {
            return Ok((false, None));
        };
        let val = query_reg_sz(key.0, None)?;
        Ok((true, val))
    }

    fn enum_subkeys(key: HKEY) -> Vec<String> {
        let mut out = Vec::new();
        let mut idx = 0u32;
        let mut buf = vec![0u16; 512];
        loop {
            let mut len = buf.len() as u32;
            let err = unsafe {
                RegEnumKeyExW(
                    key,
                    idx,
                    PWSTR(buf.as_mut_ptr()),
                    &mut len,
                    None,
                    PWSTR::null(),
                    None,
                    None,
                )
            };
            if err == ERROR_NO_MORE_ITEMS {
                break;
            }
            if err == ERROR_SUCCESS {
                out.push(String::from_utf16_lossy(&buf[..len as usize]));
            }
            idx += 1;
        }
        out
    }

    fn expand_env_vars(raw: &str) -> String {
        let mut out = String::with_capacity(raw.len());
        let chars: Vec<char> = raw.chars().collect();
        let mut i = 0;
        while i < chars.len() {
            if chars[i] == '%' {
                if let Some(rel_end) = chars[i + 1..].iter().position(|&c| c == '%') {
                    let var_name: String = chars[i + 1..i + 1 + rel_end].iter().collect();
                    if !var_name.is_empty() {
                        if let Ok(val) = std::env::var(&var_name) {
                            out.push_str(&val);
                            i += rel_end + 2;
                            continue;
                        }
                    }
                }
            }
            out.push(chars[i]);
            i += 1;
        }
        out
    }

    pub fn exe_version(path: &Path) -> String {
        let wide = to_wide(&path.to_string_lossy());
        let mut handle = 0u32;
        let size = unsafe { GetFileVersionInfoSizeW(PCWSTR(wide.as_ptr()), Some(&mut handle)) };
        if size == 0 {
            return String::new();
        }
        let mut buf = vec![0u8; size as usize];
        if unsafe { GetFileVersionInfoW(PCWSTR(wide.as_ptr()), 0, size, buf.as_mut_ptr() as _) }.is_err() {
            return String::new();
        }
        let root = to_wide("\\");
        let mut ptr: *mut std::ffi::c_void = std::ptr::null_mut();
        let mut len = 0u32;
        if !unsafe { VerQueryValueW(buf.as_ptr() as _, PCWSTR(root.as_ptr()), &mut ptr, &mut len) }.as_bool() {
            return String::new();
        }
        if ptr.is_null() || (len as usize) < size_of::<VS_FIXEDFILEINFO>() {
            return String::new();
        }
        let info = unsafe { &*(ptr as *const VS_FIXEDFILEINFO) };
        let major = info.dwFileVersionMS >> 16;
        let minor = info.dwFileVersionMS & 0xFFFF;
        let patch = info.dwFileVersionLS >> 16;
        format!("{major}.{minor}.{patch}")
    }

    pub fn registered_executable(prog_id: &str) -> Result<PathBuf, String> {
        let (_, clsid_opt) = registry_default_value(HKEY_CLASSES_ROOT, &format!(r"{prog_id}\CLSID"))?;
        let clsid = clsid_opt.ok_or_else(|| "未找到 Photoshop COM CLSID".to_string())?;
        let key_path = format!(r"CLSID\{clsid}\LocalServer32");
        let key = open_reg_key(HKEY_CLASSES_ROOT, &key_path, KEY_READ.0)?
            .ok_or_else(|| "未找到 Photoshop COM LocalServer32".to_string())?;
        let raw_exe = match query_reg_sz(key.0, Some("ServerExecutable")) {
            Ok(Some(v)) if !v.trim().is_empty() => v,
            _ => {
                let cmd = query_reg_sz(key.0, None)?
                    .ok_or_else(|| "无法识别 Photoshop COM 启动路径".to_string())?;
                parse_command_exe(&cmd)
                    .ok_or_else(|| "无法识别 Photoshop COM 启动路径".to_string())?
            }
        };
        let expanded = expand_env_vars(&raw_exe);
        let resolved = fs::canonicalize(&expanded)
            .map(|p| strip_verbatim_prefix(&p))
            .map_err(|_| "Photoshop 可执行文件不存在".to_string())?;
        let is_ps = resolved
            .file_name()
            .and_then(|n| n.to_str())
            .map(|n| n.eq_ignore_ascii_case("photoshop.exe"))
            .unwrap_or(false);
        if !is_ps {
            return Err("COM 注册未指向 Photoshop.exe".to_string());
        }
        Ok(resolved)
    }

    pub fn registered_versions() -> Vec<PhotoshopInstall> {
        let Ok(Some(root)) = open_reg_key(HKEY_CLASSES_ROOT, "", KEY_READ.0) else {
            return Vec::new();
        };
        let mut items = Vec::new();
        for name in enum_subkeys(root.0) {
            if prog_id_suffix(&name).is_none() {
                continue;
            }
            let Ok((_, Some(raw_clsid))) =
                registry_default_value(HKEY_CLASSES_ROOT, &format!(r"{name}\CLSID"))
            else {
                continue;
            };
            let Some(clsid) = normalize_guid(&raw_clsid) else {
                continue;
            };
            let Ok(path) = registered_executable(&name) else {
                continue;
            };
            let folder_name = path
                .parent()
                .and_then(|p| p.file_name())
                .and_then(|n| n.to_str())
                .unwrap_or("Photoshop")
                .to_string();
            let ver = exe_version(&path);
            items.push(PhotoshopInstall {
                id: Some(name),
                clsid: Some(clsid),
                name: folder_name,
                path: path.to_string_lossy().to_string(),
                version: ver,
            });
        }
        items.sort_by(|a, b| {
            version_tuple(&b.version)
                .cmp(&version_tuple(&a.version))
                .then_with(|| b.id.cmp(&a.id))
        });
        items
    }

    pub fn installed_paths() -> Vec<PathBuf> {
        let mut candidates = Vec::new();
        let hives = [HKEY_LOCAL_MACHINE, HKEY_CURRENT_USER];
        let views = [KEY_WOW64_64KEY.0, KEY_WOW64_32KEY.0];

        let mut scan_root = |hive: HKEY, view: u32, root: &str, field: &str, display_prefix: Option<&str>| {
            let Ok(Some(key)) = open_reg_key(hive, root, KEY_READ.0 | view) else {
                return;
            };
            for sub in enum_subkeys(key.0) {
                let Ok(Some(entry)) = open_reg_key(hive, &format!(r"{root}\{sub}"), KEY_READ.0 | view) else {
                    continue;
                };
                if let Some(prefix) = display_prefix {
                    let Ok(Some(display)) = query_reg_sz(entry.0, Some("DisplayName")) else {
                        continue;
                    };
                    if !display.starts_with(prefix) {
                        continue;
                    }
                }
                if let Ok(Some(loc)) = query_reg_sz(entry.0, Some(field)) {
                    let clean = loc.trim().trim_matches('"');
                    if !clean.is_empty() {
                        let p = PathBuf::from(expand_env_vars(clean)).join("Photoshop.exe");
                        if p.is_file() {
                            candidates.push(p);
                        }
                    }
                }
            }
        };

        for hive in hives {
            for view in views {
                scan_root(hive, view, r"SOFTWARE\Adobe\Photoshop", "ApplicationPath", None);
                scan_root(
                    hive,
                    view,
                    r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall",
                    "InstallLocation",
                    Some("Adobe Photoshop"),
                );
            }
        }

        for env_key in ["ProgramFiles", "ProgramW6432", "ProgramFiles(x86)"] {
            if let Ok(base) = std::env::var(env_key) {
                let adobe = PathBuf::from(base).join("Adobe");
                if let Ok(entries) = fs::read_dir(adobe) {
                    for entry in entries.flatten() {
                        let name = entry.file_name().to_string_lossy().to_string();
                        if name.starts_with("Adobe Photoshop") {
                            let exe = entry.path().join("Photoshop.exe");
                            if exe.is_file() {
                                candidates.push(exe);
                            }
                        }
                    }
                }
            }
        }
        candidates
    }

    fn read_user_state() -> Result<UserComState, String> {
        let (root_exists, _) = registry_default_value(HKEY_CURRENT_USER, USER_ALIAS)?;
        let clsid = registry_default_value(HKEY_CURRENT_USER, &format!(r"{USER_ALIAS}\CLSID"))?;
        let cur_ver = registry_default_value(HKEY_CURRENT_USER, &format!(r"{USER_ALIAS}\CurVer"))?;
        Ok(UserComState {
            root: root_exists,
            clsid,
            cur_ver,
        })
    }

    fn remove_key_if_empty(subkey: &str) {
        let Ok(Some(key)) = open_reg_key(HKEY_CURRENT_USER, subkey, KEY_READ.0) else {
            return;
        };
        let mut subkeys = 0u32;
        let mut values = 0u32;
        let err = unsafe {
            RegQueryInfoKeyW(
                key.0,
                PWSTR::null(),
                None,
                None,
                Some(&mut subkeys),
                None,
                None,
                Some(&mut values),
                None,
                None,
                None,
                None,
            )
        };
        drop(key);
        if err == ERROR_SUCCESS && subkeys == 0 && values == 0 {
            let wide = to_wide(subkey);
            unsafe {
                let _ = RegDeleteKeyW(HKEY_CURRENT_USER, PCWSTR(wide.as_ptr()));
            }
        }
    }

    fn write_user_state(state: &UserComState) -> Result<(), String> {
        for (field, (exists, value)) in [("CLSID", &state.clsid), ("CurVer", &state.cur_ver)] {
            let path = format!(r"{USER_ALIAS}\{field}");
            let wide_path = to_wide(&path);
            if *exists {
                let mut hkey = HKEY::default();
                let err = unsafe {
                    RegCreateKeyExW(
                        HKEY_CURRENT_USER,
                        PCWSTR(wide_path.as_ptr()),
                        0,
                        PCWSTR::null(),
                        REG_OPTION_NON_VOLATILE,
                        KEY_WRITE,
                        None,
                        &mut hkey,
                        None,
                    )
                };
                if err != ERROR_SUCCESS {
                    return Err(format!("无法写入用户注册表（错误码 {}）", err.0));
                }
                let _guard = RegKey(hkey);
                if let Some(val) = value {
                    let wide_val = to_wide(val);
                    let bytes = unsafe {
                        std::slice::from_raw_parts(wide_val.as_ptr() as *const u8, wide_val.len() * 2)
                    };
                    let set_err = unsafe { RegSetValueExW(hkey, PCWSTR::null(), 0, REG_SZ, Some(bytes)) };
                    if set_err != ERROR_SUCCESS {
                        return Err(format!("设置注册表值失败（错误码 {}）", set_err.0));
                    }
                } else {
                    let _ = unsafe { RegDeleteValueW(hkey, PCWSTR::null()) };
                }
            } else {
                if let Ok(Some(key)) = open_reg_key(HKEY_CURRENT_USER, &path, KEY_SET_VALUE.0) {
                    let _ = unsafe { RegDeleteValueW(key.0, PCWSTR::null()) };
                }
                remove_key_if_empty(&path);
            }
        }

        if state.root {
            let wide_root = to_wide(USER_ALIAS);
            let mut hkey = HKEY::default();
            let err = unsafe {
                RegCreateKeyExW(
                    HKEY_CURRENT_USER,
                    PCWSTR(wide_root.as_ptr()),
                    0,
                    PCWSTR::null(),
                    REG_OPTION_NON_VOLATILE,
                    KEY_WRITE,
                    None,
                    &mut hkey,
                    None,
                )
            };
            if err != ERROR_SUCCESS {
                return Err(format!("无法创建用户 COM 根键（错误码 {}）", err.0));
            }
            let _guard = RegKey(hkey);
        } else {
            remove_key_if_empty(USER_ALIAS);
        }

        if read_user_state()? != *state {
            return Err("未能核对 Windows COM 用户设置".to_string());
        }
        Ok(())
    }

    fn guid_to_braced_string(guid: &GUID) -> String {
        format!(
            "{{{:08x}-{:04x}-{:04x}-{:02x}{:02x}-{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}}}",
            guid.data1,
            guid.data2,
            guid.data3,
            guid.data4[0],
            guid.data4[1],
            guid.data4[2],
            guid.data4[3],
            guid.data4[4],
            guid.data4[5],
            guid.data4[6],
            guid.data4[7],
        )
    }

    fn verify_default(item: &PhotoshopInstall) -> Result<(), String> {
        let (_, clsid_opt) = registry_default_value(HKEY_CLASSES_ROOT, &format!(r"{ALIAS}\CLSID"))?;
        let (_, preferred) = registry_default_value(HKEY_CLASSES_ROOT, &format!(r"{ALIAS}\CurVer"))?;
        let expected_clsid = item
            .clsid
            .as_deref()
            .and_then(normalize_guid)
            .ok_or_else(|| "所选 Photoshop 缺少有效 CLSID".to_string())?;
        let actual_clsid = clsid_opt.as_deref().and_then(normalize_guid);
        let wide_alias = to_wide(ALIAS);
        let iid = unsafe { CLSIDFromProgID(PCWSTR(wide_alias.as_ptr())) }
            .map_err(|_| "Windows 无法解析 Photoshop.Application ProgID".to_string())?;
        let iid_str = guid_to_braced_string(&iid);
        let exe_path = registered_executable(ALIAS)?;

        if actual_clsid.as_deref() != Some(expected_clsid.as_str())
            || preferred.as_deref() != item.id.as_deref()
            || !iid_str.eq_ignore_ascii_case(&expected_clsid)
            || !exe_path.to_string_lossy().eq_ignore_ascii_case(&item.path)
        {
            return Err("Windows 默认 COM 入口未指向所选 Photoshop".to_string());
        }
        Ok(())
    }

    pub fn status(manager: &PhotoshopComDefault) -> Result<ComStatus, String> {
        let (_, clsid_opt) = registry_default_value(HKEY_CLASSES_ROOT, &format!(r"{ALIAS}\CLSID"))?;
        let (_, preferred) = registry_default_value(HKEY_CLASSES_ROOT, &format!(r"{ALIAS}\CurVer"))?;
        let clsid_norm = clsid_opt.as_deref().and_then(normalize_guid).unwrap_or_default();
        let registered = registered_versions();

        let matches: Vec<&PhotoshopInstall> = registered
            .iter()
            .filter(|item| {
                item.clsid
                    .as_deref()
                    .map(|c| c.eq_ignore_ascii_case(&clsid_norm))
                    .unwrap_or(false)
            })
            .collect();
        let matched = matches
            .iter()
            .copied()
            .find(|item| item.id.as_deref() == preferred.as_deref())
            .or_else(|| matches.first().copied());

        let mut current_path = matched.map(|m| PathBuf::from(&m.path));
        if current_path.is_none() && !clsid_norm.is_empty() {
            if let Ok(p) = registered_executable(ALIAS) {
                current_path = Some(p);
            }
        }

        let mut extra_paths = installed_paths();
        if let Some(cp) = &current_path {
            extra_paths.push(cp.clone());
        }
        let items = merge_installations(&registered, &extra_paths, &exe_version);
        let current = current_path.and_then(|cp| {
            let target = cp.to_string_lossy().to_string();
            items.iter().find(|it| it.path.eq_ignore_ascii_case(&target)).cloned()
        });
        let pending_recovery = match manager.load_backup() {
            Ok(Some(rec)) => rec.pending,
            Ok(None) => false,
            Err(_) => true,
        };
        Ok(ComStatus {
            versions: items,
            default: current,
            can_restore: manager.backup.is_file(),
            pending_recovery,
        })
    }

    pub fn switch(manager: &PhotoshopComDefault, choice: &str) -> Result<(ComStatus, String), String> {
        if prog_id_suffix(choice).is_none() {
            return Err("请选择已登记 COM 的 Photoshop 版本".to_string());
        }
        let item = registered_versions()
            .into_iter()
            .find(|entry| entry.id.as_deref() == Some(choice))
            .ok_or_else(|| "所选 Photoshop 版本已不可用或未注册 COM".to_string())?;
        let original = manager.load_backup()?;
        if let Some(ref rec) = original {
            if rec.pending {
                return Err("上次 COM 切换待恢复，请先点击“恢复原设置”".to_string());
            }
        }
        let before = read_user_state()?;
        let base_original = original
            .as_ref()
            .map(|r| r.original.clone())
            .unwrap_or_else(|| before.clone());

        atomic_write_json(
            &manager.backup,
            &ComBackupRecord {
                original: base_original.clone(),
                pending: true,
            },
        )?;

        let desired = UserComState {
            root: true,
            clsid: (true, item.clsid.clone()),
            cur_ver: (true, Some(choice.to_string())),
        };

        let attempt = (|| -> Result<ComStatus, String> {
            write_user_state(&desired)?;
            verify_default(&item)?;
            let st = status(manager)?;
            atomic_write_json(
                &manager.backup,
                &ComBackupRecord {
                    original: base_original.clone(),
                    pending: false,
                },
            )?;
            Ok(st)
        })();

        match attempt {
            Ok(st) => Ok((
                st,
                format!(
                    "Photoshop COM 默认版本已切换为 {}",
                    format_label(&item.name, &item.version)
                ),
            )),
            Err(err) => {
                let _ = write_user_state(&before);
                if let Some(orig_rec) = original {
                    let _ = atomic_write_json(&manager.backup, &orig_rec);
                } else {
                    let _ = fs::remove_file(&manager.backup);
                }
                Err(format!("COM 默认版本切换失败，已恢复切换前的设置：{err}"))
            }
        }
    }

    pub fn restore(manager: &PhotoshopComDefault) -> Result<(ComStatus, String), String> {
        let Some(record) = manager.load_backup()? else {
            return Ok((status(manager)?, "当前已使用原 Photoshop COM 设置".to_string()));
        };
        write_user_state(&record.original)?;
        let _ = fs::remove_file(&manager.backup);
        Ok((status(manager)?, "已恢复原 Photoshop COM 设置".to_string()))
    }

    pub fn process_integrity(pid: u32) -> IntegrityInfo {
        if pid == 0 {
            return IntegrityInfo {
                pid,
                rid: None,
                level: "unknown".to_string(),
            };
        }
        let handle = match unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) } {
            Ok(h) => h,
            Err(e) => {
                let code = e.code().0 as u32 & 0xFFFF;
                return IntegrityInfo {
                    pid,
                    rid: None,
                    level: if code == 5 { "access-denied" } else { "unknown" }.to_string(),
                };
            }
        };
        let mut token = HANDLE::default();
        let opened = unsafe { OpenProcessToken(handle, TOKEN_QUERY, &mut token) };
        if let Err(e) = opened {
            unsafe {
                let _ = CloseHandle(handle);
            }
            let code = e.code().0 as u32 & 0xFFFF;
            return IntegrityInfo {
                pid,
                rid: None,
                level: if code == 5 { "access-denied" } else { "unknown" }.to_string(),
            };
        }
        let mut len = 0u32;
        let _ = unsafe { GetTokenInformation(token, TokenIntegrityLevel, None, 0, &mut len) };
        let result = if len > 0 {
            let mut buf = vec![0u8; len as usize];
            if unsafe {
                GetTokenInformation(
                    token,
                    TokenIntegrityLevel,
                    Some(buf.as_mut_ptr() as _),
                    len,
                    &mut len,
                )
            }
            .is_ok()
            {
                let label = unsafe { &*(buf.as_ptr() as *const TOKEN_MANDATORY_LABEL) };
                let sid = label.Label.Sid;
                let count_ptr = unsafe { GetSidSubAuthorityCount(sid) };
                if !count_ptr.is_null() {
                    let count = unsafe { *count_ptr } as u32;
                    if count > 0 {
                        let rid_ptr = unsafe { GetSidSubAuthority(sid, count - 1) };
                        if !rid_ptr.is_null() {
                            let rid = unsafe { *rid_ptr };
                            IntegrityInfo {
                                pid,
                                rid: Some(rid),
                                level: integrity_name(Some(rid)).to_string(),
                            }
                        } else {
                            IntegrityInfo { pid, rid: None, level: "unknown".to_string() }
                        }
                    } else {
                        IntegrityInfo { pid, rid: None, level: "unknown".to_string() }
                    }
                } else {
                    IntegrityInfo { pid, rid: None, level: "unknown".to_string() }
                }
            } else {
                IntegrityInfo { pid, rid: None, level: "unknown".to_string() }
            }
        } else {
            IntegrityInfo { pid, rid: None, level: "unknown".to_string() }
        };
        unsafe {
            let _ = CloseHandle(token);
            let _ = CloseHandle(handle);
        }
        result
    }

    pub fn is_current_process_elevated() -> bool {
        let info = process_integrity(unsafe { GetCurrentProcessId() });
        info.rid.map(|r| r >= 0x3000).unwrap_or(false)
    }

    pub fn photoshop_process_ids() -> Vec<u32> {
        let Ok(snap) = (unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) }) else {
            return Vec::new();
        };
        let mut entry = PROCESSENTRY32W {
            dwSize: size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        let mut pids = Vec::new();
        if unsafe { Process32FirstW(snap, &mut entry) }.is_ok() {
            loop {
                let name = from_wide_slice(&entry.szExeFile);
                if name.eq_ignore_ascii_case("photoshop.exe") {
                    pids.push(entry.th32ProcessID);
                }
                if unsafe { Process32NextW(snap, &mut entry) }.is_err() {
                    break;
                }
            }
        }
        unsafe {
            let _ = CloseHandle(snap);
        }
        pids
    }

    fn process_executable_path(pid: u32) -> Option<PathBuf> {
        let handle = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) }.ok()?;
        let mut buf = vec![0u16; MAX_PATH as usize * 8];
        let mut size = buf.len() as u32;
        let ok = unsafe {
            QueryFullProcessImageNameW(handle, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut size)
        }
        .is_ok();
        unsafe {
            let _ = CloseHandle(handle);
        }
        if !ok {
            return None;
        }
        let raw = String::from_utf16_lossy(&buf[..size as usize]);
        let path = PathBuf::from(&raw);
        Some(fs::canonicalize(&path).map(|p| strip_verbatim_prefix(&p)).unwrap_or(path))
    }

    pub fn running_photoshop_instances(registered: &[PhotoshopInstall]) -> Vec<RunningPhotoshop> {
        let app_integrity = process_integrity(unsafe { GetCurrentProcessId() });
        let mut out = Vec::new();
        for pid in photoshop_process_ids() {
            let path = process_executable_path(pid);
            let path_str = path
                .as_ref()
                .map(|p| p.to_string_lossy().to_string())
                .unwrap_or_default();
            let integrity = process_integrity(pid);
            let (mismatch, message) = compare_integrity(&app_integrity, &integrity);
            let matched = registered
                .iter()
                .find(|it| !path_str.is_empty() && it.path.eq_ignore_ascii_case(&path_str));
            let name = matched
                .map(|m| m.name.clone())
                .or_else(|| {
                    path.as_ref()
                        .and_then(|p| p.parent())
                        .and_then(|p| p.file_name())
                        .and_then(|n| n.to_str())
                        .map(ToString::to_string)
                })
                .unwrap_or_else(|| "Photoshop".to_string());
            let version = matched
                .map(|m| m.version.clone())
                .filter(|v| !v.is_empty())
                .or_else(|| path.as_ref().map(|p| exe_version(p)))
                .unwrap_or_default();
            out.push(RunningPhotoshop {
                pid,
                path: path_str,
                name,
                version,
                id: matched.and_then(|m| m.id.clone()),
                clsid: matched.and_then(|m| m.clsid.clone()),
                integrity,
                integrity_mismatch: mismatch,
                integrity_message: message,
            });
        }
        out
    }

    pub struct SingleInstanceGuard {
        handle: HANDLE,
        pub already_running: bool,
    }

    impl SingleInstanceGuard {
        pub fn acquire(name: &str) -> Self {
            let wide = to_wide(name);
            let handle = unsafe { CreateMutexW(None, false, PCWSTR(wide.as_ptr())) }.unwrap_or_default();
            let already = unsafe { windows::Win32::Foundation::GetLastError() } == ERROR_ALREADY_EXISTS;
            Self {
                handle,
                already_running: already,
            }
        }
    }

    impl Drop for SingleInstanceGuard {
        fn drop(&mut self) {
            if !self.handle.is_invalid() {
                unsafe {
                    let _ = CloseHandle(self.handle);
                }
            }
        }
    }

    pub fn open_folder_in_explorer(path: &Path) {
        let wide_op = to_wide("open");
        let wide_path = to_wide(&path.to_string_lossy());
        unsafe {
            let _ = ShellExecuteW(
                None,
                PCWSTR(wide_op.as_ptr()),
                PCWSTR(wide_path.as_ptr()),
                PCWSTR::null(),
                PCWSTR::null(),
                SW_SHOWNORMAL,
            );
        }
    }

    pub fn process_memory_mb(pid: u32) -> Option<u64> {
        let handle = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) }.ok()?;
        let mut counters = PROCESS_MEMORY_COUNTERS_EX {
            cb: size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32,
            ..Default::default()
        };
        let ok = unsafe {
            K32GetProcessMemoryInfo(
                handle,
                (&mut counters as *mut PROCESS_MEMORY_COUNTERS_EX).cast(),
                size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32,
            )
        }
        .as_bool();
        unsafe {
            let _ = CloseHandle(handle);
        }
        if !ok {
            return None;
        }
        let bytes = counters.PrivateUsage.max(counters.WorkingSetSize) as u64;
        Some(bytes / (1024 * 1024))
    }

    pub fn memory_restart_threshold_mb() -> u64 {
        let mut status = MEMORYSTATUSEX {
            dwLength: size_of::<MEMORYSTATUSEX>() as u32,
            ..Default::default()
        };
        if unsafe { GlobalMemoryStatusEx(&mut status) }.is_ok() {
            let total_mb = status.ullTotalPhys / (1024 * 1024);
            // Trigger proactive restart once PS exceeds ~55% of physical RAM (clamped 6 GB .. 20 GB).
            return ((total_mb * 55) / 100).clamp(6144, 20480);
        }
        8192
    }

    pub fn graceful_quit_photoshop(
        app: Option<ComApp>,
        expected_pids: &[u32],
        allow_force_kill_hung: bool,
    ) -> Result<(), String> {
        // Ask Photoshop to exit cleanly via Action Manager ("quit") when COM is responsive.
        if let Some(com) = app {
            let _ = com.do_javascript(
                "try { executeAction(charIDToTypeID('quit'), undefined, DialogModes.NO); } catch(e) {}",
            );
            drop(com);
        }

        let target_set: std::collections::HashSet<u32> = expected_pids.iter().copied().collect();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(12);
        while std::time::Instant::now() < deadline {
            let alive = photoshop_process_ids();
            let still_running = if target_set.is_empty() {
                !alive.is_empty()
            } else {
                alive.iter().any(|p| target_set.contains(p))
            };
            if !still_running {
                std::thread::sleep(std::time::Duration::from_millis(600));
                return Ok(());
            }
            std::thread::sleep(std::time::Duration::from_millis(300));
        }

        if allow_force_kill_hung {
            let alive = photoshop_process_ids();
            for pid in alive {
                if !target_set.is_empty() && !target_set.contains(&pid) {
                    continue;
                }
                if let Ok(handle) = unsafe { OpenProcess(PROCESS_TERMINATE, false, pid) } {
                    let _ = unsafe { TerminateProcess(handle, 1) };
                    unsafe {
                        let _ = CloseHandle(handle);
                    }
                }
            }
            let kill_deadline = std::time::Instant::now() + std::time::Duration::from_secs(6);
            while std::time::Instant::now() < kill_deadline {
                let alive = photoshop_process_ids();
                let still_running = if target_set.is_empty() {
                    !alive.is_empty()
                } else {
                    alive.iter().any(|p| target_set.contains(p))
                };
                if !still_running {
                    std::thread::sleep(std::time::Duration::from_millis(800));
                    return Ok(());
                }
                std::thread::sleep(std::time::Duration::from_millis(250));
            }
        }

        Err("等待 Photoshop 退出超时，未强行中断（可能存在未保存弹窗）。".to_string())
    }

    pub fn wait_photoshop_ready(prog_id: &str, timeout: std::time::Duration) -> Result<ComApp, String> {
        let deadline = std::time::Instant::now() + timeout;
        let mut last_err = String::new();
        let mut launched = false;
        while std::time::Instant::now() < deadline {
            let attempt = if !launched {
                launched = true;
                ComApp::connect_or_launch(prog_id)
            } else {
                ComApp::attach_only(prog_id).or_else(|_| ComApp::connect_or_launch(prog_id))
            };
            match attempt {
                Ok(app) => {
                    if app.do_javascript("String(app.documents.length)").is_ok() {
                        return Ok(app);
                    }
                    last_err = "Photoshop 仍在初始化".to_string();
                }
                Err(err) => {
                    last_err = err;
                }
            }
            std::thread::sleep(std::time::Duration::from_millis(700));
        }
        Err(format!("重新启动 Photoshop 超时（{}）：{last_err}", prog_id))
    }

    pub fn relaunch_elevated() -> Result<(), String> {
        let exe = std::env::current_exe().map_err(|e| format!("无法获取当前程序路径：{e}"))?;
        let dir = exe.parent().unwrap_or_else(|| Path::new("."));
        let wide_op = to_wide("runas");
        let wide_exe = to_wide(&exe.to_string_lossy());
        let wide_dir = to_wide(&dir.to_string_lossy());
        let hinst = unsafe {
            ShellExecuteW(
                None,
                PCWSTR(wide_op.as_ptr()),
                PCWSTR(wide_exe.as_ptr()),
                PCWSTR::null(),
                PCWSTR(wide_dir.as_ptr()),
                SW_SHOWNORMAL,
            )
        };
        if (hinst.0 as isize) <= 32 {
            return Err("未获得管理员权限或用户取消了 UAC 确认。".to_string());
        }
        Ok(())
    }

    // Properly order drop so IDispatch is ALWAYS released BEFORE CoUninitialize!
    struct CoInitGuard(bool);
    impl Drop for CoInitGuard {
        fn drop(&mut self) {
            if self.0 {
                unsafe { CoUninitialize() };
            }
        }
    }

    /// Minimal COM IDispatch client for Photoshop.Application.<N>.
    /// Calls `DoJavaScript`, `Version`, and `Load` directly without photoshop-python-api.
    pub struct SafeComApp {
        // Declared FIRST so it is dropped BEFORE `_co`!
        dispatch: IDispatch,
        _co: CoInitGuard,
    }

    impl SafeComApp {
        fn init_com() -> Result<CoInitGuard, String> {
            let hr = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
            // S_OK (0) or S_FALSE (1) means we must CoUninitialize; RPC_E_CHANGED_MODE (0x80010106) means already initialized in another mode.
            if hr == HRESULT(0) || hr == HRESULT(1) {
                Ok(CoInitGuard(true))
            } else if hr == HRESULT(0x80010106u32 as i32) {
                Ok(CoInitGuard(false))
            } else {
                Err(format!("COM 初始化失败：0x{:08X}", hr.0 as u32))
            }
        }

        pub fn attach_only(prog_id: &str) -> Result<Self, String> {
            let co = Self::init_com()?;
            let wide = to_wide(prog_id);
            let clsid = unsafe { CLSIDFromProgID(PCWSTR(wide.as_ptr())) }
                .map_err(|e| format!("无法解析 {prog_id}：{e}"))?;
            let mut unk = None;
            unsafe { GetActiveObject(&clsid, None, &mut unk) }
                .map_err(|e| format!("无法连接运行中的 {prog_id}：{e}"))?;
            let unk = unk.ok_or_else(|| format!("未获取到运行中的 {prog_id} 实例"))?;
            let dispatch: IDispatch = windows::core::Interface::cast(&unk)
                .map_err(|e| format!("获取 IDispatch 失败：{e}"))?;
            Ok(Self { dispatch, _co: co })
        }

        pub fn connect_or_launch(prog_id: &str) -> Result<Self, String> {
            let co = Self::init_com()?;
            let wide = to_wide(prog_id);
            let clsid = unsafe { CLSIDFromProgID(PCWSTR(wide.as_ptr())) }
                .map_err(|e| format!("无法解析 {prog_id}：{e}"))?;
            let mut unk = None;
            let dispatch: IDispatch = if unsafe { GetActiveObject(&clsid, None, &mut unk) }.is_ok() {
                let unk = unk.ok_or_else(|| format!("未获取到运行中的 {prog_id} 实例"))?;
                windows::core::Interface::cast(&unk)
                    .map_err(|e| format!("获取 IDispatch 失败：{e}"))?
            } else {
                unsafe { CoCreateInstance(&clsid, None, CLSCTX_LOCAL_SERVER) }
                    .map_err(|e| format!("启动或连接 {prog_id} 失败：{e}"))?
            };
            Ok(Self { dispatch, _co: co })
        }

        fn dispid(&self, name: &str) -> Result<i32, String> {
            let wide = to_wide(name);
            let names = [PCWSTR(wide.as_ptr())];
            let mut dispid = 0i32;
            unsafe {
                self.dispatch.GetIDsOfNames(
                    &GUID::zeroed(),
                    names.as_ptr(),
                    1,
                    0x0400,
                    &mut dispid,
                )
            }
            .map_err(|e| format!("查找 COM 方法 {name} 失败：{e}"))?;
            Ok(dispid)
        }

        pub fn version(&self) -> Result<String, String> {
            let id = self.dispid("Version")?;
            let mut params = DISPPARAMS::default();
            let mut result = VARIANT::default();
            let mut excep = EXCEPINFO::default();
            let mut arg_err = 0u32;
            let invoke_res = unsafe {
                self.dispatch.Invoke(
                    id,
                    &GUID::zeroed(),
                    0x0400,
                    DISPATCH_PROPERTYGET,
                    &mut params,
                    Some(&mut result),
                    Some(&mut excep),
                    Some(&mut arg_err),
                )
            };
            if let Err(err) = invoke_res {
                unsafe {
                    let _ = VariantClear(&mut result);
                }
                return Err(format!("读取 Photoshop 版本失败：{err}"));
            }
            let text = variant_to_string(&result);
            unsafe {
                let _ = VariantClear(&mut result);
            }
            Ok(text)
        }

        pub fn do_javascript(&self, script: &str) -> Result<String, String> {
            let id = self.dispid("DoJavaScript")?;
            let mut arg = VARIANT::from(BSTR::from(script));
            let mut params = DISPPARAMS {
                rgvarg: &mut arg,
                rgdispidNamedArgs: std::ptr::null_mut(),
                cArgs: 1,
                cNamedArgs: 0,
            };
            let mut result = VARIANT::default();
            let mut excep = EXCEPINFO::default();
            let mut arg_err = 0u32;
            let invoke_res = unsafe {
                self.dispatch.Invoke(
                    id,
                    &GUID::zeroed(),
                    0x0400,
                    DISPATCH_METHOD,
                    &mut params,
                    Some(&mut result),
                    Some(&mut excep),
                    Some(&mut arg_err),
                )
            };
            unsafe {
                let _ = VariantClear(&mut arg);
            }
            if let Err(err) = invoke_res {
                let desc = excep.bstrDescription.to_string();
                unsafe {
                    let _ = VariantClear(&mut result);
                }
                if !desc.trim().is_empty() {
                    return Err(format!("Photoshop 脚本执行失败：{}", desc.trim()));
                }
                return Err(format!("Photoshop 脚本执行失败：{err}"));
            }
            let text = variant_to_string(&result);
            unsafe {
                let _ = VariantClear(&mut result);
            }
            Ok(text)
        }

        pub fn load_file(&self, file_path: &Path) -> Result<(), String> {
            let id = self.dispid("Load")?;
            let mut arg = VARIANT::from(BSTR::from(file_path.to_string_lossy().as_ref()));
            let mut params = DISPPARAMS {
                rgvarg: &mut arg,
                rgdispidNamedArgs: std::ptr::null_mut(),
                cArgs: 1,
                cNamedArgs: 0,
            };
            let mut result = VARIANT::default();
            let mut excep = EXCEPINFO::default();
            let mut arg_err = 0u32;
            let invoke_res = unsafe {
                self.dispatch.Invoke(
                    id,
                    &GUID::zeroed(),
                    0x0400,
                    DISPATCH_METHOD,
                    &mut params,
                    Some(&mut result),
                    Some(&mut excep),
                    Some(&mut arg_err),
                )
            };
            unsafe {
                let _ = VariantClear(&mut arg);
                let _ = VariantClear(&mut result);
            }
            if let Err(err) = invoke_res {
                let desc = excep.bstrDescription.to_string();
                if !desc.trim().is_empty() {
                    return Err(format!("加载文件到 Photoshop 失败：{}", desc.trim()));
                }
                return Err(format!("加载文件到 Photoshop 失败：{err}"));
            }
            Ok(())
        }
    }

    fn variant_to_string(v: &VARIANT) -> String {
        BSTR::try_from(v)
            .map(|b| b.to_string())
            .or_else(|_| i32::try_from(v).map(|n| n.to_string()))
            .or_else(|_| f64::try_from(v).map(|n| n.to_string()))
            .or_else(|_| bool::try_from(v).map(|b| b.to_string()))
            .unwrap_or_default()
    }

    // Export SafeComApp under the clean name ComApp.
    pub type ComApp = SafeComApp;

    // Suppress unused warning on internal dummy struct above if any.
    #[allow(dead_code)]
    fn _unused_check(_: HLOCAL) {}

    pub fn test_connection(manager: &PhotoshopComDefault, prefer_running: bool) -> ConnectionReport {
        let status = match manager.status() {
            Ok(s) => s,
            Err(err) => {
                return ConnectionReport {
                    ok: false,
                    connected: false,
                    message: format!("读取 Photoshop COM 状态失败：{err}"),
                };
            }
        };
        let registered: Vec<PhotoshopInstall> =
            status.versions.iter().filter(|v| v.id.is_some()).cloned().collect();
        let running = running_photoshop_instances(&registered);
        let target = match resolve_target_from_snapshot(&status, &running, prefer_running) {
            Ok(t) => t,
            Err(err) => {
                return ConnectionReport {
                    ok: false,
                    connected: false,
                    message: err,
                };
            }
        };

        if !target.running {
            return ConnectionReport {
                ok: true,
                connected: false,
                message: format!(
                    "Photoshop 未运行。当前默认 COM：{}（{}），导出时将自动启动该版本。",
                    format_label(&target.name, &target.version),
                    target.prog_id
                ),
            };
        }

        match ComApp::attach_only(&target.prog_id) {
            Ok(app) => {
                let live_ver = app.version().unwrap_or_default();
                let doc_count = app
                    .do_javascript("String(app.documents.length)")
                    .ok()
                    .and_then(|s| s.trim().parse::<i32>().ok())
                    .unwrap_or(0);
                let expected = version_tuple(&target.version);
                let actual = version_tuple(&live_ver);
                if (expected.0, expected.1) != (0, 0)
                    && (actual.0, actual.1) != (0, 0)
                    && (expected.0, expected.1) != (actual.0, actual.1)
                {
                    return ConnectionReport {
                        ok: false,
                        connected: false,
                        message: format!(
                            "COM 实例版本（{}）与运行中的 Photoshop（{}）不匹配。",
                            live_ver, target.version
                        ),
                    };
                }
                let note = if target.differs_from_default {
                    format!(
                        "（与默认 COM {} 不同，已自动匹配当前运行版本）",
                        target.default_label.as_deref().unwrap_or("其他版本")
                    )
                } else {
                    String::new()
                };
                ConnectionReport {
                    ok: true,
                    connected: true,
                    message: format!(
                        "已连通 {}（{}，当前打开 {} 个文档）{}",
                        format_label(&target.name, &target.version),
                        target.prog_id,
                        doc_count,
                        note
                    ),
                }
            }
            Err(err) => ConnectionReport {
                ok: false,
                connected: false,
                message: format!(
                    "检测到运行中的 {}，但 COM（{}）暂无法连接：{}。若刚启动请稍候重试，或确认未以不同管理员权限运行。",
                    format_label(&target.name, &target.version),
                    target.prog_id,
                    err
                ),
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prog_id_and_version_parsing() {
        assert_eq!(prog_id_suffix("Photoshop.Application.170").as_deref(), Some("170"));
        assert_eq!(prog_id_suffix("Photoshop.Application.200").as_deref(), Some("200"));
        assert_eq!(prog_id_suffix("Photoshop.Application"), None);
        assert_eq!(version_tuple("24.0.1"), (24, 0, 1));
        assert_eq!(version_tuple("26.1.0.99"), (26, 1, 0));
        assert_eq!(
            normalize_guid("{0A4D56BC-BC92-4B4E-B7DB-3577A40C75F7}").as_deref(),
            Some("{0a4d56bc-bc92-4b4e-b7db-3577a40c75f7}")
        );
        assert_eq!(
            parse_command_exe(r#""F:\Adobe Photoshop 2023\Photoshop.exe" /Automation"#).as_deref(),
            Some(r"F:\Adobe Photoshop 2023\Photoshop.exe")
        );
    }

    #[test]
    fn integrity_comparison_detects_both_directions() {
        let med = IntegrityInfo { pid: 1, rid: Some(0x2000), level: "medium".to_string() };
        let high = IntegrityInfo { pid: 2, rid: Some(0x3000), level: "high".to_string() };
        let denied = IntegrityInfo { pid: 3, rid: None, level: "access-denied".to_string() };
        assert!(compare_integrity(&med, &high).0);
        assert!(compare_integrity(&med, &denied).0);
        assert!(compare_integrity(&high, &med).0);
        assert!(!compare_integrity(&med, &med).0);
    }

    #[test]
    fn target_prefers_running_instance_over_mismatched_default() {
        let v1 = PhotoshopInstall {
            id: Some("Photoshop.Application.170".to_string()),
            clsid: Some("{00000000-0000-0000-0000-000000000170}".to_string()),
            name: "Adobe Photoshop 2023".to_string(),
            path: r"C:\Adobe\2023\Photoshop.exe".to_string(),
            version: "24.0.1".to_string(),
        };
        let v2 = PhotoshopInstall {
            id: Some("Photoshop.Application.190".to_string()),
            clsid: Some("{00000000-0000-0000-0000-000000000190}".to_string()),
            name: "Adobe Photoshop 2025".to_string(),
            path: r"C:\Adobe\2025\Photoshop.exe".to_string(),
            version: "26.1.0".to_string(),
        };
        let st = ComStatus {
            versions: vec![v2.clone(), v1.clone()],
            default: Some(v1.clone()),
            can_restore: false,
            pending_recovery: false,
        };
        let running = vec![RunningPhotoshop {
            pid: 99,
            path: v2.path.clone(),
            name: v2.name.clone(),
            version: v2.version.clone(),
            id: v2.id.clone(),
            clsid: v2.clsid.clone(),
            integrity: IntegrityInfo { pid: 99, rid: Some(0x2000), level: "medium".to_string() },
            integrity_mismatch: false,
            integrity_message: String::new(),
        }];
        let target = resolve_target_from_snapshot(&st, &running, true).unwrap();
        assert_eq!(target.prog_id, "Photoshop.Application.190");
        assert!(target.differs_from_default);
        assert!(target.running);

        let fallback = resolve_target_from_snapshot(&st, &[], true).unwrap();
        assert_eq!(fallback.prog_id, "Photoshop.Application.170");
        assert!(!fallback.running);
    }
}
