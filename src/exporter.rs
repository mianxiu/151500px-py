//! Unified batch export orchestrator over Photoshop COM DoJavaScript.

pub mod log;
mod recovery;
use log::BatchLog;
use crate::files::{export_jpgs_to_zip, ExportItem};
use crate::photoshop_com::{
    graceful_quit_photoshop, memory_restart_threshold_mb, photoshop_process_ids, process_memory_mb,
    resolve_target_from_snapshot, running_photoshop_instances, ComApp,
    PhotoshopComDefault, PhotoshopInstall, ResolvedTarget,
};
use crate::settings::ExportSettings;
use serde::{Deserialize, Serialize};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

const EXPORT_JSX: &str = include_str!("jsx/export.jsx");
const EMBEDDED_ATN: &[u8] = include_bytes!("../Assets/导出脚本初始化.atn");

#[derive(Debug, Clone, Serialize)]
struct ExportPayload {
    request_id: String,
    save_gate: String,
    file_path: String,
    export_dir: String,
    srgb: bool,
    compress: bool,
    jpg: bool,
    tiff: bool,
    size: i32,
    padding: i32,
    close_document: bool,
    shrink_source: bool,
    permissive: bool,
    sharpen: i32,
    resize_mode: String,
    scale_percent: f64,
    resize_fit: String,
    resize_axis: String,
    dimension: f64,
    height: f64,
    dimension_unit: String,
    resolution: f64,
    resolution_unit: String,
    resample: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ExportFileResult {
    pub ok: bool,
    pub main_type: String,
    pub skipped_enlargement: bool,
    pub skipped_boundary: bool,
    pub message: String,
    pub jpg_path: String,
    #[allow(dead_code)]
    pub tif_path: String,
}

#[derive(Debug, Clone)]
pub enum BatchEvent {
    Started { total: usize, target_label: String },
    RestartingPs { reason: String },
    FileDone { index: usize, result: ExportFileResult },
    ConnectionError { message: String },
    Finished {
        skipped_enlargement: Vec<String>,
        skipped_boundary: Vec<String>,
        unexpected_errors: Vec<String>,
        #[allow(dead_code)]
        restarts: usize,
        #[allow(dead_code)]
        zip_path: Option<PathBuf>,
        open_dir: Option<PathBuf>,
    },
}

/// Returns true if an error message looks like a transient Photoshop write/memory/COM/RPC
/// failure that can recover cleanly after restarting Photoshop.
pub fn is_restartable_ps_error(message: &str) -> bool {
    let lower = message.to_ascii_lowercase();
    let non_restartable = [
        "未找到 main",
        "不是智能对象",
        "需要放大",
        "没有画布内的有效可见内容",
        "无法检查 main",
        "权限不匹配",
        "只读",
        "无写入权限",
    ];
    if non_restartable.iter().any(|k| lower.contains(k)) {
        return false;
    }
    let restartable = [
        "write error",
        "写入错误",
        "could not save",
        "无法存储",
        "scratch",
        "暂存盘",
        "not enough ram",
        "内存不足",
        "out of memory",
        "general photoshop error",
        "0x800706ba",
        "0x8001010a",
        "0x80010105",
        "0x800706be",
        "rpc",
        "远程过程调用",
        "photoshop 脚本执行失败",
        "无法解析 photoshop 返回结果",
    ];
    restartable.iter().any(|k| lower.contains(k))
}

fn current_open_doc_count(app: &ComApp) -> Option<i32> {
    app.do_javascript("String(app.documents.length)")
        .ok()
        .and_then(|s| s.trim().parse::<i32>().ok())
}

fn restart_enabled(settings: &ExportSettings, initial_count: Option<i32>) -> bool {
    settings.allow_ps_restart && settings.close_document && initial_count == Some(0)
}

fn verify_version(app: &ComApp, target: &ResolvedTarget) -> Result<(), String> {
    let actual = app.version()?;
    if actual.split('.').take(2).ne(target.version.split('.').take(2)) {
        return Err(format!("Photoshop 版本与导出目标不匹配：{} / {actual}", target.version));
    }
    Ok(())
}

fn restart_candidate(app: &ComApp, target: &ResolvedTarget) -> Option<u32> {
    let pids = photoshop_process_ids();
    let [pid] = pids.as_slice() else { return None };
    verify_version(app, target).ok()?;
    (current_open_doc_count(app) == Some(0)).then_some(*pid)
}

fn safe_restart_photoshop(app: ComApp, target: &ResolvedTarget, pid: u32) -> Result<ComApp, String> {
    graceful_quit_photoshop(app, pid)?;
    let fresh = ComApp::connect_or_launch(&ResolvedTarget { running_pid: None, ..target.clone() })?;
    verify_version(&fresh, target)?;
    Ok(fresh)
}

pub fn preflight_photoshop(manager: &PhotoshopComDefault) -> Result<ResolvedTarget, String> {
    let status = manager.status()?;
    let registered: Vec<PhotoshopInstall> =
        status.versions.iter().filter(|v| v.id.is_some()).cloned().collect();
    let running = running_photoshop_instances(&registered);
    resolve_target_from_snapshot(&status, &running, true)
}

pub fn export_single_file(
    app: &ComApp,
    source_path: &Path,
    export_dir: &Path,
    settings: &ExportSettings,
    sharpen: i32,
) -> Result<ExportFileResult, String> {
    export_with_method(app, app.javascript_method()?, source_path, export_dir, settings, sharpen)
}

fn export_request_id() -> Result<String, String> {
    unsafe { windows::Win32::System::Com::CoCreateGuid() }
        .map(|id| format!("{:032x}", id.to_u128()))
        .map_err(|e| format!("无法生成本次导出标识：{e}"))
}

fn export_with_method(
    app: &ComApp,
    method: i32,
    source_path: &Path,
    export_dir: &Path,
    settings: &ExportSettings,
    sharpen: i32,
) -> Result<ExportFileResult, String> {
    let s = settings.clone().normalize();
    let request_id = export_request_id()?;
    let gate = std::env::temp_dir().join(format!("1500px-tiff-{request_id}"));
    let payload = ExportPayload {
        request_id,
        save_gate: gate.to_string_lossy().replace('\\', "/"),
        file_path: source_path.to_string_lossy().replace('\\', "/"),
        export_dir: export_dir.to_string_lossy().replace('\\', "/"),
        srgb: s.srgb,
        compress: s.compress,
        jpg: s.jpg,
        tiff: s.tiff,
        size: s.size,
        padding: s.padding,
        close_document: s.close_document,
        shrink_source: s.shrink_source,
        permissive: s.permissive,
        sharpen: sharpen.clamp(0, 3),
        resize_mode: s.resize_mode,
        scale_percent: s.scale_percent,
        resize_fit: s.resize_fit,
        resize_axis: s.resize_axis,
        dimension: s.dimension,
        height: s.height,
        dimension_unit: s.dimension_unit,
        resolution: s.resolution,
        resolution_unit: s.resolution_unit,
        resample: s.resample,
    };
    let json_arg = serde_json::to_string(&payload).map_err(|e| format!("参数序列化失败：{e}"))?;
    let script = format!("{EXPORT_JSX}({json_arg});");
    let raw = if payload.tiff {
        app.invoke_export(method, &script, &payload.request_id, Some((source_path, &gate)))?
    } else {
        app.invoke_javascript(method, &script)?
    };
    parse_export_reply(&raw, &payload.request_id)
}

fn parse_export_reply(raw: &str, expected_id: &str) -> Result<ExportFileResult, String> {
    #[derive(Deserialize)]
    struct Reply {
        request_id: String,
        #[serde(flatten)]
        result: ExportFileResult,
    }
    let reply: Reply = serde_json::from_str(raw)
        .map_err(|e| format!("无法解析 Photoshop 返回结果：{e}（原始值：{raw}）"))?;
    if reply.request_id != expected_id {
        return Err(format!("Photoshop 返回的标识与本次导出不符，结果未知（原始值：{raw}）"));
    }
    Ok(reply.result)
}

fn ensure_writable_output_dirs(
    items: &[ExportItem],
    output_dirs: &[PathBuf],
    settings: &ExportSettings,
) -> Result<(), String> {
    use std::collections::HashSet;
    let mut probed = HashSet::new();
    for dir in output_dirs {
        let mut dirs_to_check = vec![dir.clone()];
        if settings.tiff {
            dirs_to_check.push(dir.join("TIFF"));
        }
        for target_dir in dirs_to_check {
            let key = target_dir.to_string_lossy().to_lowercase();
            if !probed.insert(key) {
                continue;
            }
            fs::create_dir_all(&target_dir).map_err(|err| {
                format!(
                    "无法创建输出目录 {}：{err}。请检查文件夹权限或更换可写目录。",
                    target_dir.display()
                )
            })?;
            let probe = tempfile::Builder::new()
                .prefix(".px1500-write-check-")
                .tempfile_in(&target_dir)
                .map_err(|err| {
                    format!(
                        "输出目录无写入权限 {}：{err}。请检查文件夹权限、只读属性或 Windows 受控文件夹访问。",
                        target_dir.display()
                    )
                })?;
            drop(probe);
        }
    }

    for (item, dir) in items.iter().zip(output_dirs.iter()) {
        let stem = item
            .source_path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("");
        if stem.is_empty() {
            continue;
        }
        let mut candidates = Vec::new();
        if settings.jpg {
            candidates.push(dir.join(format!("{stem}.jpg")));
        }
        if settings.tiff {
            candidates.push(dir.join("TIFF").join(format!("{stem}.tif")));
        }
        for target_file in candidates {
            if let Ok(meta) = fs::metadata(&target_file) {
                if meta.permissions().readonly() {
                    return Err(format!(
                        "目标文件为只读，无法覆盖写入：{}。请取消只读属性或先移走旧文件。",
                        target_file.display()
                    ));
                }
            }
        }
    }
    Ok(())
}

pub fn run_batch_export<F>(
    manager: &PhotoshopComDefault,
    items: &[ExportItem],
    output_dirs: &[PathBuf],
    settings: &ExportSettings,
    zip_jpgs: bool,
    log: &mut BatchLog,
    mut on_event: F,
) where
    F: FnMut(BatchEvent),
{
    let outcome = run_batch(manager, items, output_dirs, settings, zip_jpgs, log, &mut on_event);
    log.finish(outcome.as_ref().err().map(String::as_str));
    on_event(outcome.unwrap_or_else(|message| BatchEvent::ConnectionError { message }));
}

fn run_batch(
    manager: &PhotoshopComDefault,
    items: &[ExportItem],
    output_dirs: &[PathBuf],
    settings: &ExportSettings,
    zip_jpgs: bool,
    log: &mut BatchLog,
    on_event: &mut impl FnMut(BatchEvent),
) -> Result<BatchEvent, String> {
    log.queue(items, output_dirs, settings);
    if items.len() != output_dirs.len() {
        return Err(format!("文件数 {} 与输出目录数 {} 不一致。", items.len(), output_dirs.len()));
    }
    crate::files::check_duplicate_outputs(items, output_dirs)?;
    log.stage("检查 Photoshop 版本、进程与权限");
    let target = preflight_photoshop(manager)?;
    log.line(format!("【目标】{} {} | {} | {} | {}", target.name, target.version,
        target.prog_id, target.path, log::ps_status()));
    log.stage("检查输出目录写入权限");
    ensure_writable_output_dirs(items, output_dirs, settings)?;
    log.stage(if target.running_pid.is_some() { "连接现有 Photoshop 并校验版本" } else { "通过桌面 Explorer 助手启动 Photoshop 并校验版本" });
    let mut app = ComApp::connect_or_launch(&target)?;
    verify_version(&app, &target)?;
    let initial_count = current_open_doc_count(&app);
    let allow_restart = restart_enabled(settings, initial_count);
    let mut recovery = recovery::Recovery::new(settings, initial_count);
    log.line(format!("【退出后续导】{}", recovery.status()));
    let mem_threshold_mb = memory_restart_threshold_mb();
    log.line(format!("【连接成功】已打开文档={} 本批允许重启={allow_restart} 内存阈值={mem_threshold_mb}MiB | {}",
        initial_count.map(|n| n.to_string()).unwrap_or_else(|| "未知".into()), log::ps_status()));
    let restart_every_n = settings.restart_every_n.max(0) as usize;
    let auto_restart_on_issue = settings.auto_restart_on_issue;

    on_event(BatchEvent::Started {
        total: items.len(),
        target_label: crate::photoshop_com::format_label(&target.name, &target.version),
    });

    let mut skipped_enlargement = Vec::new();
    let mut skipped_boundary = Vec::new();
    let mut unexpected_errors = Vec::new();
    let mut exported_jpgs = Vec::new();
    let mut since_last_restart = 0usize;
    let mut total_restarts = 0usize;
    let mut error_restarts = 0usize;
    let mut consecutive_slow_files = 0usize;

    for (i, (item, out_dir)) in items.iter().zip(output_dirs.iter()).enumerate() {
        // Resolve the method before marking a file as started. No file has
        // been sent to PS yet, so recovery here resumes at this exact index.
        let method = match recovery::prepare(&app)? {
            recovery::Ready::Method(method) => method,
            recovery::Ready::Exited(pid) => {
                drop(app);
                app = recovery.resume(&target, pid, i + 1, log, on_event)?;
                total_restarts += 1;
                since_last_restart = 0;
                consecutive_slow_files = 0;
                app.javascript_method()?
            }
        };
        let sharpen = item.sharpen_override.unwrap_or(settings.sharpen);
        log.begin(i, item, sharpen);
        let started_at = Instant::now();

        let mut attempt = export_with_method(&app, method, &item.source_path, out_dir, settings, sharpen);

        // Retry only a confirmed script failure. A missing COM response
        // cannot establish which files were written.
        let retry = attempt.as_ref().ok().filter(|res| {
            allow_restart && auto_restart_on_issue && error_restarts < 3
                && !res.ok && !res.skipped_enlargement && !res.skipped_boundary
                && !matches!(res.main_type.as_str(), "not_main" | "close_error")
                && is_restartable_ps_error(&res.message)
        }).and_then(|res| restart_candidate(&app, &target).map(|pid| (pid, &res.message)));

        if let Some((pid, message)) = retry {
            let reason = format!("检测到 PS 写出异常（{message}），正在重启续导");
            log.stage(&reason);
            on_event(BatchEvent::RestartingPs { reason });
            error_restarts += 1;
            match safe_restart_photoshop(app, &target, pid) {
                Ok(fresh_app) => {
                    app = fresh_app;
                    log.restarted();
                    log.stage(format!("重试第 {} 份文件 | {}", i+1, item.source_path.display()));
                    total_restarts += 1;
                    since_last_restart = 0;
                    consecutive_slow_files = 0;
                    attempt = export_single_file(&app, &item.source_path, out_dir, settings, sharpen);
                }
                Err(restart_err) => {
                    log.result(attempt.as_ref().map_err(String::as_str), started_at.elapsed().as_millis());
                    log.stage("写出失败后重启 Photoshop");
                    return Err(format!("自动重启 Photoshop 失败，批次已中止：{restart_err}"));
                }
            }
        }

        let elapsed = started_at.elapsed();
        log.result(attempt.as_ref().map_err(String::as_str), elapsed.as_millis());
        if elapsed >= Duration::from_secs(75) {
            consecutive_slow_files += 1;
        } else {
            consecutive_slow_files = 0;
        }

        match attempt {
            Ok(res) if res.main_type == "close_error" => {
                let reason = format!(
                    "第 {} 份文件未能确认关闭或还原，已停止导出，未重试。请勿保存留存的原稿，请核对已写出的文件。\n{}\n{}",
                    i + 1, item.source_path.display(), res.message
                );
                on_event(BatchEvent::FileDone { index: i, result: res });
                return Err(reason);
            }
            Ok(res) => {
                if res.skipped_enlargement {
                    skipped_enlargement.push(format!("{}\n{}", item.source_path.display(), res.message));
                } else if res.skipped_boundary {
                    skipped_boundary.push(format!("{}\n{}", item.source_path.display(), res.message));
                } else if res.ok && !res.jpg_path.is_empty() {
                    exported_jpgs.push(PathBuf::from(&res.jpg_path));
                } else if !res.ok && res.main_type != "not_main" && !res.message.is_empty() {
                    unexpected_errors.push(format!("{}\n{}", item.source_path.display(), res.message));
                }
                on_event(BatchEvent::FileDone { index: i, result: res });
            }
            Err(err) => {
                let reason = format!("第 {} 份文件的执行结果未知，未重试。{}\n{}", i + 1, item.source_path.display(), err);
                on_event(BatchEvent::FileDone {
                    index: i,
                    result: ExportFileResult {
                        ok: false,
                        main_type: "error".to_string(),
                        skipped_enlargement: false,
                        skipped_boundary: false,
                        message: reason.clone(),
                        jpg_path: String::new(),
                        tif_path: String::new(),
                    },
                });
                unexpected_errors.push(reason);
                // Invoke was attempted. Never send this item again. Only the
                // next loop iteration may launch PS, and only if work remains.
                if i + 1 < items.len() {
                    if let Err(disconnected) = verify_version(&app, &target) {
                        log.stage(format!("第 {} 份结果未知，核对 PS 是否已退出 | {disconnected}", i+1));
                        recovery::confirm_exit(&app, &disconnected)?;
                    }
                }
                continue;
            }
        }

        since_last_restart += 1;

        // Proactive safe restart between files (never after the last file, never if user had open docs).
        let has_more = i + 1 < items.len();
        if has_more && allow_restart {
            let ps_mem_mb = photoshop_process_ids()
                .first()
                .and_then(|&pid| process_memory_mb(pid))
                .unwrap_or(0);
            let proactive_reason = if restart_every_n > 0 && since_last_restart >= restart_every_n {
                Some(format!("已连续处理 {since_last_restart} 个文件，正在安全重启 PS 释放内存"))
            } else if auto_restart_on_issue && ps_mem_mb >= mem_threshold_mb {
                Some(format!(
                    "Photoshop 内存占用较高（{} MB >= {} MB），正在安全重启释放内存",
                    ps_mem_mb, mem_threshold_mb
                ))
            } else if auto_restart_on_issue && consecutive_slow_files >= 2 {
                Some("连续 2 个文件耗时异常偏长，正在安全重启 PS 防止卡顿".to_string())
            } else {
                None
            };

            if let Some((reason, pid)) = proactive_reason
                .and_then(|reason| restart_candidate(&app, &target).map(|pid| (reason, pid)))
            {
                log.stage(&reason);
                on_event(BatchEvent::RestartingPs { reason });
                match safe_restart_photoshop(app, &target, pid) {
                    Ok(fresh_app) => {
                        app = fresh_app;
                        log.restarted();
                        total_restarts += 1;
                        since_last_restart = 0;
                        consecutive_slow_files = 0;
                    }
                    Err(err) => {
                        log.issue(format!("【重启失败】{err}，尝试重新连接现有实例"));
                        // Reconnect if we failed to quit; don't abort unnecessarily if PS is still usable.
                        match ComApp::connect_or_launch(&ResolvedTarget { running_pid: Some(pid), ..target.clone() }) {
                            Ok(reconnected) if verify_version(&reconnected, &target).is_ok() && current_open_doc_count(&reconnected).is_some() => {
                                app = reconnected;
                                log.line("【重新连接成功】继续下一份文件");
                                since_last_restart = 0;
                            }
                            _ => {
                                return Err(format!("安全重启 Photoshop 失败且无法确认连接：{err}"));
                            }
                        }
                    }
                }
            }
        }
    }

    let zip_path = if zip_jpgs && !settings.permissive {
        log.stage("打包 JPG");
        match export_jpgs_to_zip(&exported_jpgs) {
            Ok(p) => p,
            Err(err) => {
                log.issue(format!("【打包失败】{err}"));
                unexpected_errors.push(format!("压缩 JPG 为 ZIP 失败：{err}"));
                None
            }
        }
    } else {
        None
    };

    let open_dir = if settings.open_folder {
        output_dirs.first().cloned()
    } else {
        None
    };

    Ok(BatchEvent::Finished {
        skipped_enlargement,
        skipped_boundary,
        unexpected_errors,
        restarts: total_restarts,
        zip_path,
        open_dir,
    })
}

pub fn load_embedded_atn(manager: &PhotoshopComDefault) -> Result<(), String> {
    let target = preflight_photoshop(manager)?;
    let app = ComApp::connect_or_launch(&target)?;
    let dir = tempfile::tempdir().map_err(|e| format!("无法创建临时目录：{e}"))?;
    let atn_path = dir.path().join("20230221.atn");
    let mut f = fs::File::create(&atn_path).map_err(|e| format!("无法写入动作文件：{e}"))?;
    f.write_all(EMBEDDED_ATN)
        .map_err(|e| format!("写入动作文件失败：{e}"))?;
    f.flush().ok();
    app.load_file(&atn_path)
}

/// Opt-in live Photoshop smoke test (`--smoke-test`) verifying real JPG/TIFF
/// exports across boundary and resize cases without modifying existing documents.
pub fn run_live_smoke_test() -> Result<String, String> {
    let manager = PhotoshopComDefault::default();
    let target = preflight_photoshop(&manager)?;
    let app = ComApp::connect_or_launch(&target)?;
    verify_version(&app, &target)?;

    let prev_id = app
        .do_javascript("app.documents.length ? String(app.activeDocument.id) : '-1'")?
        .trim()
        .to_string();
    let initial_count: i32 = app
        .do_javascript("String(app.documents.length)")?
        .trim()
        .parse()
        .map_err(|_| "无法确认测试前打开的文档数")?;
    let orig_units = app.do_javascript("String(Number(app.preferences.rulerUnits))")?;

    let dir = tempfile::tempdir().map_err(|e| format!("创建临时目录失败：{e}"))?;
    let cases: Vec<(&str, i32, i32, &str, Option<(i32, i32)>, &str, bool)> = vec![
        ("full_landscape", 4000, 2000, "fill([0,0,4000,2000]);", Some((3000, 1500)), "", false),
        ("full_portrait", 2000, 4000, "fill([0,0,2000,4000]);", Some((1500, 3000)), "", false),
        ("near_square", 2000, 2001, "fill([0,0,2000,2001]);", Some((1500, 1501)), "", false),
        ("edge_subject", 4000, 2000, "fill([0,100,3000,1900]);", Some((1500, 1500)), "", false),
        ("shrink_square", 3000, 3000, "fill([100,100,2900,2900]);", Some((1500, 1500)), "", true),
        ("full_with_shrink", 4000, 2000, "fill([0,0,4000,2000]);", Some((3000, 1500)), "", true),
        ("small_full", 600, 600, "fill([0,0,600,600]);", None, "enlarge", false),
        ("empty", 2000, 2000, "", None, "boundary", false),
        ("size_only", 2400, 1600, "fill([300,300,2100,1300]);", Some((2250, 1500)), "", true),
        ("size_placeholder", 2400, 1600, "fill([300,300,2100,1300]);", Some((2250, 1500)), "", false),
        ("size_empty_group", 2400, 1600, "fill([300,300,2100,1300]);", Some((2250, 1500)), "", false),
        ("size_art", 1600, 2400, "fill([300,300,1300,2100]);", Some((1500, 2250)), "", false),
        ("size_empty", 2000, 2000, "", None, "boundary", false),
        ("size_hidden", 2000, 2000, "fill([100,100,1900,1900]);", None, "boundary", false),
        ("size_small", 600, 600, "fill([60,60,540,540]);", None, "enlarge", false),
        ("mixed", 2400, 1600, "fill([300,300,2100,1300]);", Some((1500, 1500)), "", false),
    ];

    let mut passed = 0usize;
    let outcome = (|| -> Result<(), String> {
        for (name, w, h, body, expected_dim, expected_skip, shrink) in &cases {
            let layered_tif = *name == "size_placeholder";
            let ext = if layered_tif { "tif" } else { "psd" };
            let src = dir.path().join(format!("{name}.{ext}"));
            let out = dir.path().join(name);
            fs::create_dir_all(out.join("TIFF")).map_err(|e| e.to_string())?;

            let src_js = serde_json::to_string(&src.to_string_lossy().replace('\\', "/")).unwrap();
            let seed_id = export_request_id()?;
            let create_js = format!(
                r#"(function(){{
                    var u=app.preferences.rulerUnits,dialogs=app.displayDialogs,doc=null;
                    try{{
                        app.displayDialogs=DialogModes.NO;
                        app.preferences.rulerUnits=Units.PIXELS;
                        var bg={layered_tif} || "{name}"=="mixed" || "{name}"=="size_hidden";
                        var ppi="{name}"=="full_landscape"?300:72;
                        doc=app.documents.add({w},{h},ppi,"__1500px_export_{seed_id}__",NewDocumentMode.RGB,bg?DocumentFill.WHITE:DocumentFill.TRANSPARENT);
                        if(bg) doc.artLayers.add();
                        doc.activeLayer.name="MAIN";
                        var color=new SolidColor();color.rgb.red=80;color.rgb.green=120;color.rgb.blue=160;
                        function fill(r){{doc.selection.select([[r[0],r[1]],[r[2],r[1]],[r[2],r[3]],[r[0],r[3]]]);doc.selection.fill(color);doc.selection.deselect();}}
                        {body}
                        var test="{name}", subj=doc.activeLayer;
                        if(test=="size_art") subj.name="SIZE";
                        else {{
                            var grp=doc.layerSets.add();grp.name=test.indexOf("size_")==0?"SIZE":"MAIN";
                            subj.name="product";subj.move(grp,ElementPlacement.INSIDE);
                            if(test=="size_only") {{
                                var parent=grp;
                                for(var level=1;level<=7;level++) {{
                                    parent=parent.layerSets.add();parent.name="level"+level;
                                }}
                                parent.artLayers.add().name="nested";
                                fill([150,150,250,250]);
                            }}
                            if(test=="size_hidden") subj.visible=false;
                            if(test=="size_placeholder"||test=="size_empty_group") {{
                                var placeholder=doc.layerSets.add();placeholder.name="MAIN";
                                if(test=="size_placeholder") placeholder.artLayers.add();
                            }}
                            if(test=="mixed") {{
                                var hidden=grp.artLayers.add();fill([0,0,{w},{h}]);hidden.visible=false;hidden.allLocked=true;
                                var size=doc.layerSets.add();size.name="SIZE";size.artLayers.add().name="label";
                                fill([0,0,100,100]);fill([2300,1500,2400,1600]);
                            }}
                        }}
                        var opt={layered_tif}?new TiffSaveOptions():new PhotoshopSaveOptions();opt.layers=true;
                        if(!{layered_tif}) opt.maximizeCompatibility=true;
                        doc.saveAs(new File({src_js}),opt,true);
                        return "ok";
                    }}finally{{try{{if(doc)doc.close(SaveOptions.DONOTSAVECHANGES);}}finally{{app.preferences.rulerUnits=u;app.displayDialogs=dialogs;}}}}
                }}())"#
            );
            app.invoke_export(app.javascript_method()?, &create_js, &seed_id, None)?;

            let mut settings = ExportSettings::default();
            settings.shrink_source = *shrink;
            settings.permissive = *name == "size_only";
            settings.compress = *name != "size_art";
            let res = export_single_file(&app, &src, &out, &settings, 0)?;
            if current_open_doc_count(&app) != Some(initial_count) {
                return Err(format!("case {name} 未恢复导出前文档数量：{res:?}"));
            }

            let jpg = out.join(format!("{name}.jpg"));
            let tif = out.join("TIFF").join(format!("{name}.tif"));

            if let Some((ew, eh)) = expected_dim {
                if !res.ok {
                    return Err(format!("case {name} expected ok, got: {:?}", res));
                }
                if name.starts_with("size_") && res.main_type != "size_only" {
                    return Err(format!("case {name} did not use SIZE-only export"));
                }
                for p in [&jpg, &tif] {
                    if !p.is_file() {
                        return Err(format!("case {name} missing output {}", p.display()));
                    }
                    let p_js = serde_json::to_string(&p.to_string_lossy().replace('\\', "/")).unwrap();
                    let check_size = p == &tif && (name.starts_with("size_") || *name == "mixed");
                    let size_art = *name == "size_art";
                    let dim_raw = app.do_javascript(&format!(
                        r#"(function(){{var u=app.preferences.rulerUnits,d=null;try{{
                            app.preferences.rulerUnits=Units.PIXELS;d=app.open(new File({p_js}));
                            if({check_size}){{
                                var s={size_art}?d.artLayers.getByName("SIZE"):d.layerSets.getByName("SIZE");
                                var child={size_art}?s:s.artLayers[0];
                                if(!s.visible || !child.visible || child.kind!=LayerKind.NORMAL) return "SIZE changed";
                                if("{name}"==="size_only"){{
                                    for(var level=1;level<=7;level++) s=s.layerSets.getByName("level"+level);
                                    if(!s.artLayers.getByName("nested").visible) return "nested layers changed";
                                }}
                            }}
                            if(d.histogram[255]==d.width.as("px")*d.height.as("px")) return "blank image";
                            return d.width.as("px")+","+d.height.as("px");
                        }}finally{{if(d)d.close(SaveOptions.DONOTSAVECHANGES);app.preferences.rulerUnits=u;}}}}())"#
                    ))?;
                    let parts: Vec<i32> = dim_raw
                        .trim()
                        .split(',')
                        .filter_map(|s| s.parse::<f64>().ok().map(|v| v.round() as i32))
                        .collect();
                    if parts.as_slice() != [*ew, *eh] {
                        return Err(format!("case {name} ({}) expected {ew}x{eh}, got {dim_raw}", p.display()));
                    }
                }
            } else if *expected_skip == "enlarge" {
                if res.ok || !res.skipped_enlargement || jpg.exists() || tif.exists() {
                    return Err(format!("case {name} expected enlargement skip, got: {:?}", res));
                }
            } else if *expected_skip == "boundary" {
                if res.ok || !res.skipped_boundary || !res.message.contains("没有画布内的有效可见内容")
                    || jpg.exists() || tif.exists() {
                    return Err(format!("case {name} expected boundary skip, got: {:?}", res));
                }
            }
            if *name == "size_art" && initial_count == 0 {
                let keep = dir.path().join("keep_source");
                fs::create_dir(&keep).map_err(|e| e.to_string())?;
                settings.close_document = false;
                settings.tiff = false;
                let kept = export_single_file(&app, &src, &keep, &settings, 0)?;
                if !kept.ok || !keep.join("size_art.jpg").is_file() {
                    return Err(format!("case keep_source failed: {kept:?}"));
                }
                let state = app.do_javascript(&format!(r#"(function(){{
                    var d=app.activeDocument;
                    if(app.documents.length!=={initial_count}+1 || d.fullName.fsName!==new File({src_js}).fsName ||
                       Math.round(d.width.as("px"))!=={w} || Math.round(d.height.as("px"))!=={h} ||
                       d.layers.length!==1 || d.layers[0].name!=="SIZE") return "source not restored";
                    d.close(SaveOptions.DONOTSAVECHANGES);
                    return String(app.documents.length);
                }})()"#))?;
                if state.trim() != initial_count.to_string() {
                    return Err(format!("case keep_source: {state}"));
                }
            }
            passed += 1;
        }
        Ok(())
    })();

    // Always restore active document and clean up any leftover smoke docs.
    let dir_js = serde_json::to_string(&dir.path().to_string_lossy().replace('\\', "/")).unwrap();
    let _ = app.do_javascript(&format!(
        r#"(function(){{
            for(var i=app.documents.length-1;i>=0;i--){{
                var d=app.documents[i];
                try{{if(d.fullName.parent.fsName.replace(/\\/g,"/").indexOf({dir_js})==0)d.close(SaveOptions.DONOTSAVECHANGES);}}catch(e){{}}
            }}
            for(var j=0;j<app.documents.length;j++){{if(String(app.documents[j].id)=={prev_id})app.activeDocument=app.documents[j];}}
        }}())"#,
        prev_id = serde_json::to_string(&prev_id).unwrap()
    ));

    outcome?;

    let final_count: i32 = app
        .do_javascript("String(app.documents.length)")?
        .trim()
        .parse()
        .unwrap_or(-1);
    let final_units = app.do_javascript("String(Number(app.preferences.rulerUnits))")?;
    if final_count != initial_count {
        return Err(format!("文档数量变化：原 {initial_count}，现 {final_count}"));
    }
    if final_units.trim() != orig_units.trim() {
        return Err(format!("标尺单位未恢复：原 {orig_units}，现 {final_units}"));
    }
    Ok(format!(
        "PASS: {} 项真实 Photoshop ({}) JPG/TIFF 导出与边界验证全部通过，原文档与标尺设置完好。",
        passed,
        crate::photoshop_com::format_label(&target.name, &target.version)
    ))
}

#[cfg(test)]
mod stress;

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn previous_file_reply_is_never_counted_as_current_success() {
        let raw = r#"{"request_id":"first","ok":true,"main_type":"main_set","skipped_enlargement":false,"skipped_boundary":false,"message":"","jpg_path":"first.jpg","tif_path":""}"#;
        assert!(parse_export_reply(raw, "first").unwrap().ok);
        assert!(parse_export_reply(raw, "second").unwrap_err().contains("标识"));
        assert!(parse_export_reply("{}", "second").is_err());
    }

    #[test]
    #[ignore = "requires a running Photoshop with no open documents"]
    fn live_size_batch_crosses_old_restart_interval() {
        let manager = PhotoshopComDefault::default();
        let target = preflight_photoshop(&manager).unwrap();
        let app = ComApp::attach_only(&target.prog_id).unwrap();
        assert!(restart_candidate(&app, &target).is_some());
        let pids = photoshop_process_ids();
        let dir = TempDir::new().unwrap();
        let seed = dir.path().join("seed.psd");
        let path = serde_json::to_string(&seed.to_string_lossy().replace('\\', "/")).unwrap();
        app.do_javascript(&format!(r#"(function(){{
            var dialogs=app.displayDialogs;
            var d=app.documents.add(UnitValue(96,"px"),UnitValue(64,"px"),72,"__size_batch__",
                NewDocumentMode.RGB,DocumentFill.TRANSPARENT);
            try {{
                app.displayDialogs=DialogModes.NO;
                d.activeLayer.name="SIZE";
                var color=new SolidColor();color.rgb.red=80;color.rgb.green=120;color.rgb.blue=160;
                d.selection.selectAll();d.selection.fill(color);d.selection.deselect();
                var opt=new PhotoshopSaveOptions();opt.layers=true;opt.maximizeCompatibility=true;
                d.saveAs(new File({path}),opt,true);
                return "ok";
            }} finally {{ try{{d.close(SaveOptions.DONOTSAVECHANGES);}}finally{{app.displayDialogs=dialogs;}} }}
        }}())"#)).unwrap();
        let out = dir.path().join("out");
        let items: Vec<_> = (0..26).map(|n| {
            let path = dir.path().join(format!("size_{n}.psd"));
            fs::copy(&seed, &path).unwrap();
            ExportItem::new(path, out.clone())
        }).collect();
        let settings = ExportSettings {
            resize_mode: "scale".into(),
            scale_percent: 50.0,
            open_folder: false,
            tiff: false,
            ..ExportSettings::default()
        };
        let mut done = 0;
        let mut finished = false;
        let mut log = BatchLog::new(dir.path(), items.len());
        run_batch_export(&manager, &items, &vec![out.clone(); items.len()], &settings, false, &mut log, |event| {
            match event {
                BatchEvent::Started { total, .. } => assert_eq!(total, items.len()),
                BatchEvent::FileDone { index, result } => {
                    assert_eq!(index, done);
                    assert!(result.ok && result.main_type == "size_only", "{result:?}");
                    assert!(out.join(format!("size_{index}.jpg")).is_file());
                    done += 1;
                }
                BatchEvent::Finished { restarts: 0, .. } => finished = true,
                unexpected => panic!("{unexpected:?}"),
            }
        });
        assert!(finished && done == items.len());
        assert_eq!(pids, photoshop_process_ids());
        assert_eq!(current_open_doc_count(&app), Some(0));
    }

    #[test]
    fn write_preflight_skips_tiff_dir_when_disabled_and_rejects_readonly_target() {
        let dir = TempDir::new().unwrap();
        let src = dir.path().join("sample.psd");
        let out = dir.path().join("out");
        let item = ExportItem::new(src, out.clone());

        let mut jpg_only = ExportSettings::default();
        jpg_only.jpg = true;
        jpg_only.tiff = false;
        ensure_writable_output_dirs(&[item.clone()], &[out.clone()], &jpg_only).unwrap();
        assert!(out.is_dir());
        assert!(!out.join("TIFF").exists());

        // Mark target JPG read-only and verify preflight catches it cleanly.
        let existing_jpg = out.join("sample.jpg");
        fs::write(&existing_jpg, b"old").unwrap();
        let mut perms = fs::metadata(&existing_jpg).unwrap().permissions();
        perms.set_readonly(true);
        fs::set_permissions(&existing_jpg, perms).unwrap();

        let err = ensure_writable_output_dirs(&[item], &[out], &jpg_only).unwrap_err();
        assert!(err.contains("只读"));

        // Restore writable so TempDir cleanup succeeds on Windows.
        let mut perms = fs::metadata(&existing_jpg).unwrap().permissions();
        perms.set_readonly(false);
        fs::set_permissions(&existing_jpg, perms).unwrap();
    }

    #[test]
    fn restart_needs_permission_and_a_confirmed_empty_session() {
        let mut settings = ExportSettings::default();
        assert!(!restart_enabled(&settings, Some(0)));
        settings.allow_ps_restart = true;
        assert!(restart_enabled(&settings, Some(0)));
        assert!(!restart_enabled(&settings, Some(1)));
        assert!(!restart_enabled(&settings, None));
        settings.close_document = false;
        assert!(!restart_enabled(&settings, Some(0)));
    }

    #[test]
    fn restartable_error_classifier_distinguishes_ps_failures_from_content_errors() {
        assert!(is_restartable_ps_error("Photoshop 脚本执行失败：Could not save because of a write error"));
        assert!(is_restartable_ps_error("RPC 服务器不可用 (0x800706BA)"));
        assert!(is_restartable_ps_error("General Photoshop error occurred"));
        assert!(!is_restartable_ps_error("未找到 MAIN 图层或图层组。"));
        assert!(!is_restartable_ps_error("需要放大：可用尺寸 600×600 px"));
        assert!(!is_restartable_ps_error("目标文件为只读，无法覆盖写入"));
    }
}
