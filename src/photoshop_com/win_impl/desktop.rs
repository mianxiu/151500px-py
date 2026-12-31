//! Start Photoshop once, from Explorer's interactive desktop. The exporter
//! only attaches to COM; the same executable serves as the short-lived worker.
use super::*;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use windows::core::Interface;
use windows::Win32::Foundation::HWND;
use windows::Win32::System::Com::CoCreateGuid;
use windows::Win32::UI::Shell::{
    IShellDispatch2, IShellFolderViewDual, IShellWindows, IWebBrowserApp, ShellWindows,
    SWC_DESKTOP, SWFO_NEEDDISPATCH,
};
use windows::Win32::UI::WindowsAndMessaging::GetWindowThreadProcessId;

mod compatibility;

const VERSION: &str = env!("CARGO_PKG_VERSION");
const TIMEOUT: Duration = Duration::from_secs(120);

#[derive(Serialize, Deserialize, PartialEq, Eq)]
struct Request {
    id: String,
    version: String,
    started_ms: u64,
    prog_id: String,
    executable: PathBuf,
}

#[derive(Serialize, Deserialize)]
struct Receipt {
    id: String,
    version: String,
    result: Result<String, String>,
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

fn root() -> PathBuf {
    default_data_dir().join("photoshop-start")
}

fn valid_id(id: &str) -> bool {
    id.len() == 32 && id.bytes().all(|b| b.is_ascii_hexdigit())
}

fn read_request(dir: &Path) -> Result<Request, String> {
    let bytes = fs::read(dir.join("active.json")).map_err(|e| format!("读取启动请求失败：{e}"))?;
    let req: Request = serde_json::from_slice(&bytes).map_err(|e| format!("启动请求无效：{e}"))?;
    if !valid_id(&req.id)
        || !req.prog_id.is_ascii()
        || (req.prog_id != ALIAS && prog_id_suffix(&req.prog_id).is_none())
    {
        return Err("启动请求身份或 Photoshop COM 标识无效".into());
    }
    Ok(req)
}

fn validate_request(req: &Request, id: &str, now: u64) -> Result<(), String> {
    if req.id != id || req.version != VERSION {
        return Err("启动请求身份或版本不匹配".into());
    }
    if !matches!(now.checked_sub(req.started_ms), Some(0..=89_999)) {
        return Err("启动请求已过期".into());
    }
    Ok(())
}

fn claim(dir: &Path, id: &str) -> Result<Request, String> {
    let req = read_request(dir)?;
    validate_request(&req, id, now_ms())?;
    fs::File::create_new(dir.join(format!("{id}.claimed")))
        .map_err(|e| format!("启动请求已消费或无法锁定：{e}"))?;
    let current = read_request(dir)?;
    validate_request(&current, id, now_ms())?;
    if current != req {
        return Err("启动目标已改变".into());
    }
    Ok(req)
}

pub fn launch_worker(id: &str) -> Result<(), String> {
    let dir = root();
    let req = claim(&dir, id)?;
    let result = (|| {
        if registered_executable(&req.prog_id)? != req.executable {
            return Err("Photoshop COM 注册路径已改变，未启动".into());
        }
        let app = SafeComApp::activate_in_worker(&req.prog_id)?;
        app.version()
    })();
    atomic_write_json(
        &dir.join(format!("{id}.result.json")),
        &Receipt {
            id: req.id,
            version: req.version,
            result,
        },
    )
}

fn explorer_desktop() -> Result<IShellDispatch2, String> {
    // Obtain the desktop's hosted Application rather than a standalone Shell object.
    let (browser, pid) = unsafe {
        let shell: IShellWindows = CoCreateInstance(&ShellWindows, None, CLSCTX_LOCAL_SERVER)
            .map_err(|e| format!("无法获取桌面 ShellWindows：{e}"))?;
        let zero = VARIANT::from(0i32);
        let mut hwnd = 0i32;
        let browser: IWebBrowserApp = shell
            .FindWindowSW(&zero, &zero, SWC_DESKTOP, &mut hwnd, SWFO_NEEDDISPATCH)
            .and_then(|d| d.cast())
            .map_err(|e| format!("无法获取桌面 Explorer：{e}"))?;
        let desktop = browser.HWND().map_err(|e| e.to_string())?;
        let mut pid = 0;
        GetWindowThreadProcessId(HWND(desktop.0 as *mut _), Some(&mut pid));
        (browser, pid)
    };
    let image = process_executable_path(pid).ok_or("无法确认桌面 Explorer 的进程路径")?;
    if !image
        .file_name()
        .is_some_and(|n| n.eq_ignore_ascii_case("explorer.exe"))
    {
        return Err("桌面不属于 Explorer，已取消启动".into());
    }
    unsafe {
        let view: IShellFolderViewDual = browser
            .Document()
            .and_then(|d| d.cast())
            .map_err(|e| e.to_string())?;
        view.Application()
            .and_then(|d| d.cast())
            .map_err(|e| format!("获取桌面启动接口失败：{e}"))
    }
}

fn receipt(dir: &Path, req: &Request) -> Result<Option<Receipt>, String> {
    let bytes = match fs::read(dir.join(format!("{}.result.json", req.id))) {
        Ok(data) => data,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(format!("无法读取启动结果：{e}")),
    };
    let report: Receipt =
        serde_json::from_slice(&bytes).map_err(|e| format!("启动结果无效：{e}"))?;
    if report.id != req.id || report.version != req.version {
        return Err("启动结果身份不匹配，未重复启动".into());
    }
    Ok(Some(report))
}

fn clear_confirmed(dir: &Path, req: &Request) -> Result<(), String> {
    if &read_request(dir)? != req {
        return Err("启动请求已改变，保留原始记录".into());
    }
    fs::remove_file(dir.join("active.json")).map_err(|e| format!("无法清理已完成请求：{e}"))?;
    let _ = fs::remove_file(dir.join(format!("{}.claimed", req.id)));
    let _ = fs::remove_file(dir.join(format!("{}.result.json", req.id)));
    Ok(())
}

fn check_previous(dir: &Path) -> Result<(), String> {
    if dir
        .join("active.json")
        .try_exists()
        .map_err(|e| e.to_string())?
    {
        let prior = read_request(dir)?;
        if receipt(dir, &prior)?.is_none() {
            return Err("上次桌面助手的启动结果仍未知，未重复启动。请确认 Photoshop 状态。".into());
        }
        clear_confirmed(dir, &prior)?;
    }
    Ok(())
}

fn start_once(target: &ResolvedTarget) -> Result<(), String> {
    let _co = SafeComApp::init_com()?;
    let guard = SingleInstanceGuard::acquire(r"Local\151500px-export-ps-launch");
    if guard.handle.is_invalid() || guard.already_running {
        return Err("无法独占启动请求，未重复启动 Photoshop".into());
    }
    let dir = root();
    check_previous(&dir)?;
    let executable = registered_executable(&target.prog_id)?;
    if !executable
        .to_string_lossy()
        .eq_ignore_ascii_case(&target.path)
    {
        return Err("Photoshop 安装路径与选定目标不一致".into());
    }
    #[cfg(not(test))]
    let app = std::env::current_exe().map_err(|e| e.to_string())?;
    // Rust's test harness does not expose the normal launch-worker CLI.
    #[cfg(test)]
    let app = {
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("dist/1500px-export 产品图导出插件.exe");
        if std::env::var("STRESS_EXIT_AFTER_13").as_deref() != Ok("yes")
            || exe_version(&path) != VERSION
        {
            return Err("真实退出验证需要明确启用并准备同版本发布程序。".into());
        }
        path
    };
    let exe = BSTR::from_wide(&app.as_os_str().encode_wide().collect::<Vec<_>>())
        .map_err(|e| e.to_string())?;
    let working = app.parent().ok_or("导出程序目录无效")?;
    let desktop = explorer_desktop()?;
    if !photoshop_process_ids().is_empty() {
        return Ok(());
    }
    let guid = unsafe { CoCreateGuid() }.map_err(|e| e.to_string())?;
    let req = Request {
        id: format!("{:032x}", guid.to_u128()),
        version: VERSION.into(),
        started_ms: now_ms(),
        prog_id: target.prog_id.clone(),
        executable,
    };
    atomic_write_json(&dir.join("active.json"), &req)?;
    let args = format!("--ps-launch-worker {}", req.id);
    unsafe {
        desktop.ShellExecute(
            &exe,
            &VARIANT::from(BSTR::from(args.as_str())),
            &VARIANT::from(BSTR::from(working.to_string_lossy().as_ref())),
            &VARIANT::from(BSTR::from("open")),
            &VARIANT::from(0i32),
        )
    }
    .map_err(|e| format!("桌面助手启动结果未知，未重复启动：{e}"))?;
    let deadline = Instant::now() + TIMEOUT;
    while Instant::now() < deadline {
        if let Some(report) = receipt(&dir, &req)? {
            clear_confirmed(&dir, &req)?;
            report.result?;
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(250));
    }
    Err("桌面助手在 120 秒内未返回结果，启动状态未知，未重复启动。".into())
}

fn selected_pid(target: &ResolvedTarget) -> Result<u32, String> {
    let mut matches = photoshop_process_ids().into_iter().filter(|&pid| {
        process_executable_path(pid)
            .is_some_and(|p| p.to_string_lossy().eq_ignore_ascii_case(&target.path))
    });
    let pid = matches
        .next()
        .ok_or("目标 Photoshop 已退出或安装路径不匹配，未重复启动。")?;
    if matches.next().is_some() || target.running_pid.is_some_and(|expected| expected != pid) {
        return Err("Photoshop 进程已改变或有多个相同版本，无法确认目标会话。".into());
    }
    Ok(pid)
}

pub(super) struct ProcessWatch {
    pid: u32,
    handle: OwnedHandle,
}

impl ProcessWatch {
    fn open(pid: u32) -> Result<Self, String> {
        use windows::Win32::System::Threading::PROCESS_SYNCHRONIZE;
        let handle = unsafe {
            let h = OpenProcess(PROCESS_SYNCHRONIZE, false, pid)
                .map_err(|e| format!("无法跟踪 Photoshop 进程 {pid}：{e}"))?;
            OwnedHandle::from_raw_handle(h.0)
        };
        Ok(Self { pid, handle })
    }

    pub(super) fn exited_pid(&self, wait_ms: u32) -> Result<Option<u32>, String> {
        use windows::Win32::Foundation::{WAIT_OBJECT_0, WAIT_TIMEOUT};
        use windows::Win32::System::Threading::WaitForSingleObject;
        match unsafe { WaitForSingleObject(HANDLE(self.handle.as_raw_handle()), wait_ms) } {
            WAIT_OBJECT_0 => Ok(Some(self.pid)),
            WAIT_TIMEOUT => Ok(None),
            _ => Err(format!(
                "无法确认 PS 进程 {} 是否退出：{}",
                self.pid,
                std::io::Error::last_os_error()
            )),
        }
    }
}

pub(super) fn connect(target: &ResolvedTarget) -> Result<ComApp, String> {
    if target.running_pid.is_none() && photoshop_process_ids().is_empty() {
        start_once(target)?;
    }
    let pid = selected_pid(target)?;
    let process = ProcessWatch::open(pid)?;
    let deadline = Instant::now() + Duration::from_secs(60);
    loop {
        let attempt = ComApp::attach_only(&target.prog_id).and_then(|app| {
            let version = app.version()?;
            if version
                .split('.')
                .take(2)
                .ne(target.version.split('.').take(2))
            {
                return Err(format!(
                    "Photoshop 版本不符：{version} / {}",
                    target.version
                ));
            }
            app.do_javascript("String(app.documents.length)")?
                .trim()
                .parse::<usize>()
                .map_err(|_| "无法确认 Photoshop 文档状态".to_string())?;
            Ok(app)
        });
        if selected_pid(target)? != pid {
            return Err("连接期间 Photoshop 会话已改变".into());
        }
        match attempt {
            Ok(mut app) => {
                app.process = Some(process);
                if app.exited_pid(0)?.is_some() {
                    return Err("连接期间 Photoshop 已退出".into());
                }
                return Ok(app);
            }
            Err(e) if Instant::now() >= deadline => {
                return Err(format!("等待 Photoshop 就绪超时：{e}"))
            }
            Err(_) => std::thread::sleep(Duration::from_millis(500)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn process_watch_distinguishes_running_and_exited_processes() {
        use std::process::{Command, Stdio};
        let current = ProcessWatch::open(std::process::id()).unwrap();
        assert_eq!(current.exited_pid(0).unwrap(), None);
        let mut child = Command::new(std::env::current_exe().unwrap())
            .arg("--list")
            .stdout(Stdio::null())
            .spawn()
            .unwrap();
        let watch = ProcessWatch::open(child.id()).unwrap();
        assert!(child.wait().unwrap().success());
        assert_eq!(watch.exited_pid(0).unwrap(), Some(child.id()));
        assert_eq!(current.exited_pid(0).unwrap(), None);
    }

    fn request() -> Request {
        Request {
            id: "abcd".repeat(8),
            version: VERSION.into(),
            started_ms: now_ms(),
            prog_id: "Photoshop.Application.160".into(),
            executable: r"C:\Test\Photoshop.exe".into(),
        }
    }

    #[test]
    fn worker_only_accepts_a_current_matching_request_once() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        let mut req = request();
        let now = req.started_ms;
        assert!(validate_request(&req, &req.id, now - 1).is_err());
        assert!(validate_request(&req, &req.id, now + 90_000).is_err());
        assert!(validate_request(&req, &req.id, now + 89_999).is_ok());
        req.version = "older".into();
        assert!(validate_request(&req, &req.id, now).is_err());
        req.version = VERSION.into();
        atomic_write_json(&dir.join("active.json"), &req).unwrap();
        assert!(claim(dir, "../other").is_err());
        assert!(claim(dir, &req.id).is_ok());
        assert!(claim(dir, &req.id).is_err());
    }

    #[test]
    fn unknown_or_wrong_receipt_keeps_original_request_blocked() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        let req = request();
        let active = dir.join("active.json");
        atomic_write_json(&active, &req).unwrap();
        claim(dir, &req.id).unwrap();
        assert!(check_previous(dir).is_err());
        let result = dir.join(format!("{}.result.json", req.id));
        let mut report = Receipt {
            id: "0".repeat(32),
            version: req.version.clone(),
            result: Ok("23.3.1".into()),
        };
        atomic_write_json(&result, &report).unwrap();
        assert!(check_previous(dir).is_err());
        assert!(active.is_file() && result.is_file());
        report.id = req.id.clone();
        atomic_write_json(&result, &report).unwrap();
        check_previous(dir).unwrap();
        assert_eq!(fs::read_dir(dir).unwrap().count(), 0);
        assert!(claim(dir, &req.id).is_err());
    }
}
