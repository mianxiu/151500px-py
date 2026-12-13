//! Unified batch export orchestrator over Photoshop COM DoJavaScript.

use crate::files::{export_jpgs_to_zip, ExportItem};
use crate::photoshop_com::{
    graceful_quit_photoshop, memory_restart_threshold_mb, photoshop_process_ids, process_memory_mb,
    resolve_target_from_snapshot, running_photoshop_instances, wait_photoshop_ready, ComApp,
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

fn safe_restart_photoshop(
    app: Option<ComApp>,
    prog_id: &str,
    had_user_docs_before_batch: bool,
    is_error_recovery: bool,
) -> Result<ComApp, String> {
    if had_user_docs_before_batch {
        return Err("批次开始前 Photoshop 已有其他打开的文档，已跳过自动重启以保护原稿。".to_string());
    }
    if let Some(ref com) = app {
        if let Some(count) = current_open_doc_count(com) {
            if count > 0 {
                if !is_error_recovery {
                    return Err(format!(
                        "Photoshop 当前仍有 {count} 个打开的文档，已跳过自动重启以保护原稿。"
                    ));
                }
                // Error recovery with 0 initial user docs: close any leftover batch document without saving.
                let _ = com.do_javascript(
                    "try { while(app.documents.length > 0) { app.documents[app.documents.length - 1].close(SaveOptions.DONOTSAVECHANGES); } } catch(e) {}",
                );
            }
        }
    }

    let pids = photoshop_process_ids();
    // Only allow force termination if recovering from a hung/crashed PS and we confirmed 0 pre-existing user docs.
    graceful_quit_photoshop(app, &pids, is_error_recovery)?;
    wait_photoshop_ready(prog_id, Duration::from_secs(45))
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
    let s = settings.clone().normalize();
    let payload = ExportPayload {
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
    let raw = app.do_javascript(&script)?;
    serde_json::from_str::<ExportFileResult>(&raw)
        .map_err(|e| format!("无法解析 Photoshop 返回结果：{e}（原始值：{raw}）"))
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
    mut on_event: F,
) where
    F: FnMut(BatchEvent),
{
    let target = match preflight_photoshop(manager) {
        Ok(t) => t,
        Err(err) => {
            on_event(BatchEvent::ConnectionError { message: err });
            return;
        }
    };

    if let Err(err) = ensure_writable_output_dirs(items, output_dirs, settings) {
        on_event(BatchEvent::ConnectionError { message: err });
        return;
    }

    let mut app = match ComApp::connect_or_launch(&target.prog_id) {
        Ok(a) => a,
        Err(err) => {
            on_event(BatchEvent::ConnectionError { message: err });
            return;
        }
    };

    let had_user_docs = current_open_doc_count(&app).unwrap_or(0) > 0;
    let mem_threshold_mb = memory_restart_threshold_mb();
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
        let sharpen = item.sharpen_override.unwrap_or(settings.sharpen);
        let started_at = Instant::now();

        let mut attempt = export_single_file(&app, &item.source_path, out_dir, settings, sharpen);

        // If a transient write/memory/COM error occurred, safely restart PS and retry this file ONCE.
        let need_retry = match &attempt {
            Err(err) => auto_restart_on_issue && is_restartable_ps_error(err),
            Ok(res) => {
                !res.ok
                    && !res.skipped_enlargement
                    && !res.skipped_boundary
                    && res.main_type != "not_main"
                    && auto_restart_on_issue
                    && is_restartable_ps_error(&res.message)
            }
        };

        if need_retry && error_restarts < 3 && !had_user_docs && settings.close_document {
            let reason = match &attempt {
                Err(e) => format!("检测到 PS 异常/写出失败（{e}），正在重启续导"),
                Ok(r) => format!("检测到 PS 写出异常（{}），正在重启续导", r.message),
            };
            on_event(BatchEvent::RestartingPs { reason });
            error_restarts += 1;
            match safe_restart_photoshop(Some(app), &target.prog_id, had_user_docs, true) {
                Ok(fresh_app) => {
                    app = fresh_app;
                    total_restarts += 1;
                    since_last_restart = 0;
                    consecutive_slow_files = 0;
                    attempt = export_single_file(&app, &item.source_path, out_dir, settings, sharpen);
                }
                Err(restart_err) => {
                    on_event(BatchEvent::ConnectionError {
                        message: format!("自动重启 Photoshop 失败，批次已中止：{restart_err}"),
                    });
                    return;
                }
            }
        }

        let elapsed = started_at.elapsed();
        if elapsed >= Duration::from_secs(75) {
            consecutive_slow_files += 1;
        } else {
            consecutive_slow_files = 0;
        }

        match attempt {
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
                unexpected_errors.push(format!("{}\n{}", item.source_path.display(), err));
                on_event(BatchEvent::FileDone {
                    index: i,
                    result: ExportFileResult {
                        ok: false,
                        main_type: "error".to_string(),
                        skipped_enlargement: false,
                        skipped_boundary: false,
                        message: err,
                        jpg_path: String::new(),
                        tif_path: String::new(),
                    },
                });
            }
        }

        since_last_restart += 1;

        // Proactive safe restart between files (never after the last file, never if user had open docs).
        let has_more = i + 1 < items.len();
        if has_more && !had_user_docs && settings.close_document {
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

            if let Some(reason) = proactive_reason {
                on_event(BatchEvent::RestartingPs { reason });
                match safe_restart_photoshop(Some(app), &target.prog_id, had_user_docs, false) {
                    Ok(fresh_app) => {
                        app = fresh_app;
                        total_restarts += 1;
                        since_last_restart = 0;
                        consecutive_slow_files = 0;
                    }
                    Err(err) => {
                        // Reconnect if we failed to quit; don't abort unnecessarily if PS is still usable.
                        match wait_photoshop_ready(&target.prog_id, Duration::from_secs(15)) {
                            Ok(reconnected) => {
                                app = reconnected;
                                since_last_restart = 0;
                            }
                            Err(_) => {
                                on_event(BatchEvent::ConnectionError {
                                    message: format!("安全重启 Photoshop 失败：{err}"),
                                });
                                return;
                            }
                        }
                    }
                }
            }
        }
    }

    let zip_path = if zip_jpgs && !settings.permissive {
        match export_jpgs_to_zip(&exported_jpgs) {
            Ok(p) => p,
            Err(err) => {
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

    on_event(BatchEvent::Finished {
        skipped_enlargement,
        skipped_boundary,
        unexpected_errors,
        restarts: total_restarts,
        zip_path,
        open_dir,
    });
}

pub fn load_embedded_atn(manager: &PhotoshopComDefault) -> Result<(), String> {
    let target = preflight_photoshop(manager)?;
    let app = ComApp::connect_or_launch(&target.prog_id)?;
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
    let app = ComApp::connect_or_launch(&target.prog_id)?;

    let prev_id = app
        .do_javascript("app.documents.length ? String(app.activeDocument.id) : '-1'")?
        .trim()
        .to_string();
    let initial_count: i32 = app
        .do_javascript("String(app.documents.length)")?
        .trim()
        .parse()
        .unwrap_or(0);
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
    ];

    let mut passed = 0usize;
    let outcome = (|| -> Result<(), String> {
        for (name, w, h, body, expected_dim, expected_skip, shrink) in &cases {
            let src = dir.path().join(format!("{name}.psd"));
            let out = dir.path().join(name);
            fs::create_dir_all(out.join("TIFF")).map_err(|e| e.to_string())?;

            let src_js = serde_json::to_string(&src.to_string_lossy().replace('\\', "/")).unwrap();
            let create_js = format!(
                r#"(function(){{
                    var u=app.preferences.rulerUnits;
                    try{{
                        app.preferences.rulerUnits=Units.PIXELS;
                        var doc=app.documents.add({w},{h},72,"__smoke__","RGB"=="RGB"?NewDocumentMode.RGB:NewDocumentMode.RGB,DocumentFill.TRANSPARENT);
                        doc.activeLayer.name="MAIN";
                        var color=new SolidColor();color.rgb.red=80;color.rgb.green=120;color.rgb.blue=160;
                        function fill(r){{doc.selection.select([[r[0],r[1]],[r[2],r[1]],[r[2],r[3]],[r[0],r[3]]]);doc.selection.fill(color);doc.selection.deselect();}}
                        {body}
                        var subj=doc.activeLayer;var grp=doc.layerSets.add();grp.name="MAIN";
                        subj.name="product";subj.move(grp,ElementPlacement.INSIDE);
                        var opt=new PhotoshopSaveOptions();opt.layers=true;
                        doc.saveAs(new File({src_js}),opt,true);
                        doc.close(SaveOptions.DONOTSAVECHANGES);
                        return "ok";
                    }}finally{{app.preferences.rulerUnits=u;}}
                }}())"#
            );
            app.do_javascript(&create_js)?;

            let mut settings = ExportSettings::default();
            settings.shrink_source = *shrink;
            let res = export_single_file(&app, &src, &out, &settings, 0)?;

            let jpg = out.join(format!("{name}.jpg"));
            let tif = out.join("TIFF").join(format!("{name}.tif"));

            if let Some((ew, eh)) = expected_dim {
                if !res.ok {
                    return Err(format!("case {name} expected ok, got: {:?}", res));
                }
                for p in [&jpg, &tif] {
                    if !p.is_file() {
                        return Err(format!("case {name} missing output {}", p.display()));
                    }
                    let p_js = serde_json::to_string(&p.to_string_lossy().replace('\\', "/")).unwrap();
                    let dim_raw = app.do_javascript(&format!(
                        r#"(function(){{var u=app.preferences.rulerUnits,d=null;try{{app.preferences.rulerUnits=Units.PIXELS;d=app.open(new File({p_js}));return d.width.as("px")+","+d.height.as("px");}}finally{{if(d)d.close(SaveOptions.DONOTSAVECHANGES);app.preferences.rulerUnits=u;}}}}())"#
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
                if res.ok || !res.skipped_boundary || jpg.exists() || tif.exists() {
                    return Err(format!("case {name} expected boundary skip, got: {:?}", res));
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
mod tests {
    use super::*;
    use tempfile::TempDir;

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
    fn restartable_error_classifier_distinguishes_ps_failures_from_content_errors() {
        assert!(is_restartable_ps_error("Photoshop 脚本执行失败：Could not save because of a write error"));
        assert!(is_restartable_ps_error("RPC 服务器不可用 (0x800706BA)"));
        assert!(is_restartable_ps_error("General Photoshop error occurred"));
        assert!(!is_restartable_ps_error("未找到 MAIN 图层或图层组。"));
        assert!(!is_restartable_ps_error("需要放大：可用尺寸 600×600 px"));
        assert!(!is_restartable_ps_error("目标文件为只读，无法覆盖写入"));
    }
}
