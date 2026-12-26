//! Keep the running transcript until success is confirmed. Only issues leave a log.
use super::{
    photoshop_process_ids, process_memory_mb, ExportFileResult, ExportItem, ExportSettings,
};
use std::fs;
use std::io::{self, Write};
use std::os::windows::ffi::OsStringExt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use tempfile::NamedTempFile;

pub const FOLDER: &str = "151500PX-Export 导出日志";

pub fn directory() -> io::Result<PathBuf> {
    use windows::Win32::System::Com::CoTaskMemFree;
    use windows::Win32::UI::Shell::{FOLDERID_Desktop, SHGetKnownFolderPath, KF_FLAG_DEFAULT};
    // Respect desktops redirected to another drive or OneDrive.
    let desktop = unsafe {
        let raw = SHGetKnownFolderPath(&FOLDERID_Desktop, KF_FLAG_DEFAULT, None)
            .map_err(|e| io::Error::other(format!("无法定位 Windows 桌面。{e}")))?;
        let path = PathBuf::from(std::ffi::OsString::from_wide(raw.as_wide()));
        CoTaskMemFree(Some(raw.0.cast()));
        path
    };
    if !desktop.is_absolute() {
        return Err(io::Error::other("Windows 桌面路径无效。"));
    }
    Ok(desktop.join(FOLDER))
}

fn timestamp() -> String {
    let t = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
    format!(
        "{:04}-{:02}-{:02} {:02}:{:02}:{:02}.{:03}",
        t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond, t.wMilliseconds
    )
}

fn create(dir: &Path) -> io::Result<NamedTempFile> {
    fs::create_dir_all(dir)?;
    let stamp = timestamp().replace(' ', "_").replace(':', "-");
    tempfile::Builder::new()
        .prefix(&format!("export-{stamp}-"))
        .suffix(".临时记录.txt")
        .disable_cleanup(true)
        .tempfile_in(dir)
}

pub(super) fn ps_status() -> String {
    let pids = photoshop_process_ids();
    let parts: Vec<_> = pids
        .iter()
        .map(|&pid| {
            let mb = process_memory_mb(pid)
                .map(|m| m.to_string())
                .unwrap_or_else(|| "?".into());
            format!("PID={pid} 内存={mb}MiB")
        })
        .collect();
    if parts.is_empty() {
        "未检测到 PS 进程".into()
    } else {
        parts.join(", ")
    }
}

struct Sink {
    file: Option<NamedTempFile>,
    warning: Option<String>,
    last_record: Instant,
    keep: bool,
    #[cfg(test)]
    transcript: String,
}

// Shared only for the UI's exit notification and nonfatal I/O warnings.
#[derive(Clone)]
pub struct LogHandle(Arc<Mutex<Sink>>);

impl LogHandle {
    fn append(&self, text: &str, last: bool, issue: bool) {
        let mut sink = self.0.lock().unwrap_or_else(|e| e.into_inner());
        sink.keep |= issue;
        sink.last_record = Instant::now();
        let Some(file) = sink.file.as_mut() else {
            return;
        };
        let line = format!(
            "[{}] {}\r\n",
            timestamp(),
            text.replace('\r', "").replace('\n', " ↵ ")
        );
        // File is unbuffered. Each record reaches Windows before the next COM call.
        if let Err(e) = file.write_all(line.as_bytes()).and_then(|_| {
            if last {
                file.as_file().sync_data()
            } else {
                Ok(())
            }
        }) {
            sink.warning = Some(format!("写入导出日志失败，已保留临时记录。{e}"));
            sink.file = None;
            return;
        }
        if last {
            let file = sink.file.take().unwrap();
            #[cfg(test)]
            {
                sink.transcript = fs::read_to_string(file.path()).unwrap();
            }
            if sink.keep {
                let dest = file.path().with_extension("").with_extension("log");
                if let Err(e) = file.persist_noclobber(dest) {
                    sink.warning = Some(format!(
                        "无法保存异常日志，临时记录仍在 {}。{}",
                        e.file.path().display(),
                        e.error
                    ));
                }
            } else if let Err(e) = file.close() {
                sink.warning = Some(format!("导出已完成，但未能清理本批临时记录。{e}"));
            }
        }
    }

    pub fn take_warning(&self) -> Option<String> {
        self.0.try_lock().ok()?.warning.take()
    }

    // No COM call here: a blocked Photoshop call is exactly what we want to diagnose.
    pub fn note_wait(&self) {
        let waiting = self
            .0
            .try_lock()
            .is_ok_and(|s| s.file.is_some() && s.last_record.elapsed().as_secs() >= 60);
        if waiting {
            self.append(
                &format!(
                    "【等待中】已连续 60 秒未收到新进度，尚不能确认结果 | {}",
                    ps_status()
                ),
                false,
                true,
            );
        }
    }

    pub fn interrupt(&self, reason: &str) {
        self.append(&format!("【批次中断】{reason}"), true, true);
    }
}

pub struct BatchLog {
    pub handle: LogHandle,
    started: Instant,
    total: usize,
    ok: usize,
    skipped: usize,
    failed: usize,
    unknown: usize,
    current: Option<(usize, PathBuf)>,
    restarts: usize,
    stage: String,
}

impl BatchLog {
    pub fn on_desktop(total: usize) -> Self {
        match directory() {
            Ok(dir) => Self::new(&dir, total),
            Err(e) => Self::init(None, Some(format!("无法创建桌面导出日志。{e}")), total),
        }
    }

    pub fn new(dir: &Path, total: usize) -> Self {
        let (file, warning) = match create(dir) {
            Ok(f) => (Some(f), None),
            Err(e) => (
                None,
                Some(format!("无法创建导出日志 {}。{e}", dir.display())),
            ),
        };
        Self::init(file, warning, total)
    }

    fn init(file: Option<NamedTempFile>, warning: Option<String>, total: usize) -> Self {
        let log = Self {
            handle: LogHandle(Arc::new(Mutex::new(Sink {
                file,
                warning,
                last_record: Instant::now(),
                keep: false,
                #[cfg(test)]
                transcript: String::new(),
            }))),
            started: Instant::now(),
            total,
            ok: 0,
            skipped: 0,
            failed: 0,
            unknown: 0,
            current: None,
            restarts: 0,
            stage: "检查导出设置".into(),
        };
        log.line(format!(
            "【批次开始】151500PX-Export {} | 总数={total} | 本机时间 | 仅有开始记录的文件结果未知",
            env!("CARGO_PKG_VERSION")
        ));
        log
    }

    pub fn line(&self, msg: impl AsRef<str>) {
        self.handle.append(msg.as_ref(), false, false);
    }

    pub fn issue(&self, msg: impl AsRef<str>) {
        self.handle.append(msg.as_ref(), false, true);
    }

    #[cfg(test)]
    pub(super) fn transcript(&self) -> String {
        self.handle.0.lock().unwrap().transcript.clone()
    }

    #[cfg(test)]
    pub(super) fn pending_path(&self) -> PathBuf {
        self.handle
            .0
            .lock()
            .unwrap()
            .file
            .as_ref()
            .unwrap()
            .path()
            .to_owned()
    }

    pub fn queue(&self, items: &[ExportItem], dirs: &[PathBuf], s: &ExportSettings) {
        self.line(format!("【设置】模式={} 尺寸={} 边距={} JPG={} TIFF={} sRGB={} 压缩={} 缩小原图={} 宽容={} 关文档={} 允许重启={} 间隔={} 异常重启={} 退出后续导={}",
            s.resize_mode,s.size,s.padding,s.jpg,s.tiff,s.srgb,s.compress,s.shrink_source,s.permissive,s.close_document,s.allow_ps_restart,s.restart_every_n,s.auto_restart_on_issue,s.resume_after_ps_exit));
        for (i, item) in items.iter().enumerate() {
            let dir = dirs
                .get(i)
                .map(|p| p.display().to_string())
                .unwrap_or_default();
            self.line(format!(
                "【队列】{}/{} | {} → {dir}",
                i + 1,
                self.total,
                item.source_path.display()
            ));
        }
    }

    pub fn stage(&mut self, stage: impl Into<String>) {
        self.stage = stage.into();
        self.line(format!("【阶段】{}", self.stage));
    }

    pub fn begin(&mut self, i: usize, item: &ExportItem, sharpen: i32) {
        self.current = Some((i + 1, item.source_path.clone()));
        self.stage = format!("等待 Photoshop 返回第 {} 份结果", i + 1);
        self.line(format!(
            "【文件开始】{}/{} | {} | 锐化={sharpen} | {}",
            i + 1,
            self.total,
            item.source_path.display(),
            ps_status()
        ));
    }

    pub fn result(&mut self, result: Result<&ExportFileResult, &str>, elapsed_ms: u128) {
        let (status, mut detail) = match result {
            Ok(r) => {
                let status = if r.ok {
                    self.ok += 1;
                    "成功"
                } else if r.skipped_boundary {
                    self.skipped += 1;
                    "跳过·边界检查"
                } else if r.skipped_enlargement {
                    self.skipped += 1;
                    "跳过·需要放大"
                } else if r.main_type == "not_main" {
                    self.skipped += 1;
                    "跳过·图层结构"
                } else {
                    self.failed += 1;
                    "失败"
                };
                let mut detail = format!("类型={}", r.main_type);
                for (label, path) in [("JPG", &r.jpg_path), ("TIFF", &r.tif_path)] {
                    if !path.is_empty() {
                        detail.push_str(&format!(" | {label}={path}"));
                    }
                }
                if !r.message.is_empty() {
                    detail.push_str(&format!(" | {}", r.message));
                }
                (status, detail)
            }
            Err(e) => {
                self.unknown += 1;
                ("结果未知", e.to_string())
            }
        };
        let (n, path) = self.current.take().unwrap_or_default();
        if let Ok(r) = result {
            if !r.ok && r.message.starts_with("【打开源文件】") {
                if let Err(error) = fs::metadata(&path) {
                    detail.push_str(&format!(" | 无法访问源文件（报错后检查）{error}"));
                }
            }
        }
        self.line(format!(
            "【文件{status}】{n}/{} | {} | {elapsed_ms}ms | {detail} | {}",
            self.total,
            path.display(),
            ps_status()
        ));
        self.stage = format!("第 {n} 份处理结束");
    }

    pub fn restarted(&mut self) {
        self.restarts += 1;
        self.stage(format!("PS 重启并重新连接成功 | {}", ps_status()));
    }

    pub fn finish(&mut self, reason: Option<&str>) {
        let unknown = self.unknown + usize::from(self.current.is_some());
        let pending = self
            .total
            .saturating_sub(self.ok + self.failed + self.skipped + unknown);
        let label = match reason {
            Some(err) => format!("【批次中断】阶段={} | 原因={err}", self.stage),
            None => "【批次结束】".to_string(),
        };
        let issue = reason.is_some()
            || self.ok != self.total
            || self.restarts > 0
            || self.skipped + self.failed + unknown > 0;
        self.handle.append(&format!("{label} | 总数={} 成功={} 跳过={} 失败={} 结果未知={unknown} 未开始={pending} 重启={} 耗时={}ms | {}",
            self.total,self.ok,self.skipped,self.failed,self.restarts,self.started.elapsed().as_millis(),ps_status()),true,issue);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    fn read_log(dir: &Path) -> String {
        let file = fs::read_dir(dir).unwrap().next().unwrap().unwrap().path();
        fs::read_to_string(file).unwrap()
    }

    #[test]
    fn unfinished_request_and_exit_are_never_reported_as_success() {
        let d = tempdir().unwrap();
        let mut log = BatchLog::new(d.path(), 2);
        let item = ExportItem::new("中文 样本.psd".into(), "out".into());
        log.begin(0, &item, 0);
        let before = read_log(d.path());
        assert!(before.contains("文件开始") && before.contains("中文 样本.psd"));
        log.handle.0.lock().unwrap().last_record =
            Instant::now() - std::time::Duration::from_secs(61);
        log.handle.note_wait();
        log.handle.interrupt("窗口关闭，结果未知");
        log.finish(None);
        let text = read_log(d.path());
        assert!(text.contains("等待中") && text.trim_end().ends_with("窗口关闭，结果未知"));
        assert!(!text.contains("批次结束"));
        assert_eq!(log.handle.take_warning(), None);
    }

    #[test]
    fn records_partial_outputs_unknown_results_and_abort_counts() {
        let d = tempdir().unwrap();
        let mut log = BatchLog::new(d.path(), 4);
        let item = ExportItem::new("a.psd".into(), "out".into());
        log.begin(0, &item, 1);
        let partial = ExportFileResult {
            ok: false,
            main_type: "main_set".into(),
            skipped_boundary: false,
            skipped_enlargement: false,
            message: "保存 JPG 失败\r\n磁盘已满".into(),
            jpg_path: String::new(),
            tif_path: "out/TIFF/a.tif".into(),
        };
        log.result(Ok(&partial), 120);
        log.begin(1, &item, 0);
        log.result(Err("RPC 失败"), 310);
        log.begin(2, &item, 0);
        log.finish(Some("导出线程异常退出"));
        let text = read_log(d.path());
        assert!(text.contains("TIFF=out/TIFF/a.tif") && text.contains("保存 JPG 失败 ↵ 磁盘已满"));
        assert!(text.contains("【文件结果未知】2/4") && text.contains("RPC 失败"));
        assert!(text.contains("失败=1 结果未知=2 未开始=1"));
        assert!(text.contains("原因=导出线程异常退出"));
    }

    #[test]
    fn records_missing_source_with_original_photoshop_error() {
        let d = tempdir().unwrap();
        let mut log = BatchLog::new(d.path(), 1);
        let item = ExportItem::new(d.path().join("不存在.psd"), d.path().join("out"));
        log.begin(0, &item, 0);
        let error = ExportFileResult {
            ok: false,
            main_type: "none".into(),
            skipped_enlargement: false,
            skipped_boundary: false,
            message: "【打开源文件】Photoshop error (JSX 486)".into(),
            jpg_path: String::new(),
            tif_path: String::new(),
        };
        log.result(Ok(&error), 123);
        log.finish(None);
        let text = read_log(d.path());
        let line = text.lines().find(|s| s.contains("【文件失败】")).unwrap();
        assert!(line.contains("不存在.psd") && line.contains("无法访问源文件"));
        assert!(line.contains("Photoshop error (JSX 486)") && line.contains("123ms"));
        assert!(!line.contains("JPG="));
    }

    #[test]
    fn preflight_abort_lists_unstarted_files_without_photoshop() {
        let d = tempdir().unwrap();
        let out = PathBuf::from("out");
        let items = [
            ExportItem::new("a.psd".into(), out.clone()),
            ExportItem::new("a.tif".into(), out.clone()),
        ];
        let mut log = BatchLog::new(d.path(), items.len());
        let mut aborted = false;
        super::super::run_batch_export(
            &Default::default(),
            &items,
            &[out.clone(), out],
            &ExportSettings::default(),
            false,
            &mut log,
            |event| {
                aborted = matches!(event, super::super::BatchEvent::ConnectionError { .. });
            },
        );
        assert!(aborted);
        let text = read_log(d.path());
        assert!(text.contains("同名输出") && text.contains("未开始=2"));
        assert!(text.contains("a.psd") && text.contains("a.tif"));
        assert!(!text.contains("文件开始"));
    }

    #[test]
    fn only_clean_success_removes_its_own_transcript() {
        let d = tempdir().unwrap();
        let existing = d.path().join("old.log");
        fs::write(&existing, "untouched").unwrap();
        for issue in ["", "wait", "restart", "zip", "skip"] {
            let mut log = BatchLog::new(d.path(), 1);
            let pending = log.pending_path();
            let saved = pending.with_extension("").with_extension("log");
            let item = ExportItem::new("样本.psd".into(), "out".into());
            log.begin(0, &item, 0);
            match issue {
                "wait" => {
                    log.handle.0.lock().unwrap().last_record =
                        Instant::now() - std::time::Duration::from_secs(61);
                    log.handle.note_wait();
                }
                "restart" => log.restarted(),
                "zip" => log.issue("打包失败"),
                _ => {}
            }
            let result = ExportFileResult {
                ok: issue != "skip",
                main_type: "size_only".into(),
                skipped_enlargement: issue == "skip",
                skipped_boundary: false,
                message: String::new(),
                jpg_path: "样本.jpg".into(),
                tif_path: String::new(),
            };
            log.result(Ok(&result), 12);
            log.finish(None);
            assert_eq!(log.handle.take_warning(), None);
            assert!(!pending.exists());
            assert_eq!(saved.exists(), !issue.is_empty(), "{issue}");
            if saved.exists() {
                assert_eq!(fs::read_to_string(saved).unwrap(), log.transcript());
            }
        }
        assert_eq!(fs::read_to_string(existing).unwrap(), "untouched");
    }

    #[test]
    fn independent_batches_and_unwritable_log_path() {
        let d = tempdir().unwrap();
        for _ in 0..2 {
            let mut log = BatchLog::new(d.path(), 0);
            log.finish(Some("测试中断"));
            assert_eq!(log.handle.take_warning(), None);
        }
        assert_eq!(fs::read_dir(d.path()).unwrap().count(), 2);
        let mut log = BatchLog::new(
            &fs::read_dir(d.path())
                .unwrap()
                .next()
                .unwrap()
                .unwrap()
                .path(),
            1,
        );
        assert!(log.handle.take_warning().is_some());
        log.finish(None);
        assert!(log.handle.take_warning().is_none());
    }
}
