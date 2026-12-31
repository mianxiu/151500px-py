//! Compact 2023-style single-column Rust egui UI for 151500PX-Export,
//! with crisp Windows 1px borders, colored vector icons (replacing emoji
//! from the 2023 Qt edition), per-user Photoshop COM switching, and
//! non-blocking background export.

use crate::exporter::{load_embedded_atn, run_batch_export, BatchEvent};
use crate::exporter::log::{self, BatchLog, LogHandle};
use crate::files::{
    collect_dropped, collect_folder, deduplicate,
    default_export_dir_for_file, ExportItem,
};
use crate::photoshop_com::{
    format_install_label, format_label, is_current_process_elevated, open_folder_in_explorer,
    relaunch_elevated, running_photoshop_instances, test_connection, ComStatus,
    PhotoshopComDefault, PhotoshopInstall, RunningPhotoshop,
};
use crate::settings::{ExportSettings, SettingsStore};
use crate::uxp_install::{UxpInstaller, UxpStatus, PLUGIN_VERSION as UXP_BUILTIN_VERSION};
use eframe::egui::{
    self, Align2, Color32, ColorImage, Context, FontData, FontDefinitions, FontFamily, FontId,
    Painter, Pos2, Rect, Response, RichText, Rounding, ScrollArea, Sense, Stroke, TextStyle,
    TextureHandle, TextureOptions, Vec2, Visuals,
};
use std::collections::BTreeSet;
use std::fs;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::{Duration, Instant};

const TIP_PNG: &[u8] = include_bytes!("../Assets/tip.png");

const COMPRESS_TOOLTIP: &str = "不压缩可能会因为源文件过大无法裁剪。\n\
SIZE 只随画布缩放，不参与压缩。仅有 SIZE 或 MAIN 为空时，无需添加占位组。\n\
【添加不压缩 MAIN 标记（MIAN-DONTMERGE）】说明：\n\
标记后 MAIN 子图层会自动转为智能对象，可能导致组内调整图层效果变化，请仅给拼合组合图标记。";

const SHRINK_TOOLTIP: &str = "只在必要时启用，开启后仅对主体像素长宽都大于目标尺寸的图预先缩小 MAIN。";

#[derive(Debug, Clone, Copy)]
enum IconKind {
    Folder,
    PsFile,
    Plus,
    ActionDoc,
    Book,
    Gear,
    Warning,
    Export,
}

#[derive(Debug, Clone)]
struct NoticeDialog {
    title: String,
    summary: String,
    details: String,
    is_error: bool,
}

pub struct ExportApp {
    store: SettingsStore,
    settings: ExportSettings,
    size_text: String,
    padding_text: String,
    restart_n_text: String,

    com_manager: PhotoshopComDefault,
    com_status: Option<ComStatus>,
    running_ps: Vec<RunningPhotoshop>,
    selected_com_id: Option<String>,
    com_tip: String,
    com_tip_ok: Option<bool>,

    uxp_installer: UxpInstaller,
    uxp_status: UxpStatus,
    uxp_tip: String,
    uxp_tip_ok: Option<bool>,

    items: Vec<ExportItem>,
    selected_rows: BTreeSet<usize>,
    last_clicked_row: Option<usize>,

    dirty_since: Option<Instant>,

    exporting: bool,
    export_progress: (usize, usize),
    export_target_label: String,
    export_restart_reason: String,
    export_rx: Option<Receiver<BatchEvent>>,
    export_log: Option<LogHandle>,

    show_options_window: bool,
    show_tip_window: bool,
    tip_texture: Option<TextureHandle>,
    confirm_import_atn: bool,
    notices: Vec<NoticeDialog>,
}

impl ExportApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        install_system_cjk_fonts(&cc.egui_ctx);
        configure_classic_windows_visuals(&cc.egui_ctx);

        let store = SettingsStore::load(None);
        let mut settings = store.current.clone().normalize();
        settings.resize_mode = "legacy".to_string();
        settings.destination = "source".to_string();

        let size_text = settings.size.to_string();
        let padding_text = settings.padding.to_string();
        let restart_n_text = settings.restart_every_n.to_string();
        let uxp_installer = UxpInstaller::default();
        let uxp_status = uxp_installer.status();

        let mut app = Self {
            store,
            settings,
            size_text,
            padding_text,
            restart_n_text,
            com_manager: PhotoshopComDefault::default(),
            com_status: None,
            running_ps: Vec::new(),
            selected_com_id: None,
            com_tip: "免管理员权限切换当前用户默认 COM，可随时恢复。".to_string(),
            com_tip_ok: None,
            uxp_installer,
            uxp_status,
            uxp_tip: "内置于本程序，免 .ccx；支持 PS 23.3+（安装/卸载需先关闭 PS）。".to_string(),
            uxp_tip_ok: None,
            items: Vec::new(),
            selected_rows: BTreeSet::new(),
            last_clicked_row: None,
            dirty_since: None,
            exporting: false,
            export_progress: (0, 0),
            export_target_label: String::new(),
            export_restart_reason: String::new(),
            export_rx: None,
            export_log: None,
            show_options_window: false,
            show_tip_window: false,
            tip_texture: None,
            confirm_import_atn: false,
            notices: Vec::new(),
        };
        app.refresh_com(None);
        app
    }

    fn refresh_com(&mut self, custom_tip: Option<(String, Option<bool>)>) {
        match self.com_manager.status() {
            Ok(st) => {
                let registered: Vec<PhotoshopInstall> =
                    st.versions.iter().filter(|v| v.id.is_some()).cloned().collect();
                self.running_ps = running_photoshop_instances(&registered);

                let prev = self.selected_com_id.clone();
                let keep_prev = prev
                    .as_ref()
                    .map(|id| st.versions.iter().any(|v| v.id.as_deref() == Some(id.as_str())))
                    .unwrap_or(false);
                if !keep_prev {
                    self.selected_com_id = st
                        .default
                        .as_ref()
                        .and_then(|d| d.id.clone())
                        .or_else(|| st.versions.iter().find_map(|v| v.id.clone()));
                }

                if let Some((msg, ok)) = custom_tip {
                    self.com_tip = msg;
                    self.com_tip_ok = ok;
                } else if st.pending_recovery {
                    self.com_tip = "上次 COM 切换未完成，请先点击“恢复原设置”。".to_string();
                    self.com_tip_ok = Some(false);
                } else {
                    self.com_tip = "免管理员权限切换当前用户默认 COM，可随时恢复。".to_string();
                    self.com_tip_ok = None;
                }
                self.com_status = Some(st);
            }
            Err(err) => {
                self.com_status = None;
                self.running_ps.clear();
                self.com_tip = format!("读取 Photoshop COM 失败：{err}");
                self.com_tip_ok = Some(false);
            }
        }
    }

    fn mark_dirty(&mut self) {
        self.dirty_since = Some(Instant::now());
    }

    fn parse_size_inputs(&self) -> Result<(i32, i32), String> {
        let size = self
            .size_text
            .trim()
            .parse::<i32>()
            .ok()
            .filter(|v| (1500..=10000).contains(v))
            .ok_or_else(|| "请输入有效输出宽高（1500–10000）。".to_string())?;
        let padding = self
            .padding_text
            .trim()
            .parse::<i32>()
            .ok()
            .filter(|v| (0..=200).contains(v))
            .ok_or_else(|| "请输入有效内边距（0–200）。".to_string())?;
        Ok((size, padding))
    }

    fn persist_now(&mut self) {
        self.dirty_since = None;
        if let Ok((size, padding)) = self.parse_size_inputs() {
            self.settings.size = size;
            self.settings.padding = padding;
        }
        if let Ok(n) = self.restart_n_text.trim().parse::<i32>() {
            self.settings.restart_every_n = n.clamp(0, 500);
        }
        if !self.settings.jpg && !self.settings.tiff {
            return;
        }
        self.store.current = self.settings.clone().normalize();
        let _ = self.store.save();
    }

    fn run_connection_test(&mut self, show_modal: bool) {
        self.refresh_com(None);
        let report = test_connection(&self.com_manager, true);
        self.com_tip = report.message.clone();
        self.com_tip_ok = Some(report.ok);
        if show_modal {
            self.notices.push(NoticeDialog {
                title: "Photoshop 连接检查".to_string(),
                summary: report.message,
                details: String::new(),
                is_error: !report.ok,
            });
        }
    }

    fn open_export_logs(&mut self) {
        match log::directory().and_then(|dir| fs::create_dir_all(&dir).map(|_|dir)) {
            Ok(dir) => open_folder_in_explorer(&dir),
            Err(e) => self.notices.push(NoticeDialog {
                title: "无法打开导出日志".into(),
                summary: e.to_string(),
                details: format!("桌面\\{}",log::FOLDER),
                is_error: true,
            }),
        }
    }

    fn start_export(&mut self, ctx: &Context) {
        if self.items.is_empty() {
            self.notices.push(NoticeDialog {
                title: "导出".to_string(),
                summary: "请先选择要导出的文件。".to_string(),
                details: String::new(),
                is_error: false,
            });
            return;
        }
        let mut log = BatchLog::on_desktop(self.items.len());
        let inputs = if !self.settings.jpg && !self.settings.tiff {
            Err("请至少选择一种导出格式（JPG 或 TIFF）。".to_string())
        } else {
            self.parse_size_inputs()
        };
        let (size, padding) = match inputs {
            Ok(v) => v,
            Err(err) => {
                log.finish(Some(&err));
                self.notices.push(NoticeDialog {
                    title: "检查导出设置".to_string(),
                    summary: err,
                    details: log.handle.take_warning().unwrap_or_default(),
                    is_error: true,
                });
                return;
            }
        };
        self.settings.size = size;
        self.settings.padding = padding;
        self.settings.resize_mode = "legacy".to_string();
        self.settings.destination = "source".to_string();
        self.settings.open_folder = true;

        let output_dirs: Vec<PathBuf> = self
            .items
            .iter()
            .map(|it| it.source_export_dir.clone())
            .collect();
        self.persist_now();
        for item in &mut self.items {
            item.status_prefix.clear();
            item.tooltip.clear();
        }

        let (tx, rx) = mpsc::channel();
        let manager = self.com_manager.clone();
        let items = self.items.clone();
        let settings = self.settings.clone().normalize();
        let ctx_clone = ctx.clone();

        self.exporting = true;
        self.export_progress = (0, items.len());
        self.export_target_label.clear();
        self.export_restart_reason.clear();
        self.export_rx = Some(rx);
        self.export_log = Some(log.handle.clone());

        let worker = thread::Builder::new().name("export".into()).spawn(move || {
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                run_batch_export(&manager, &items, &output_dirs, &settings, false, &mut log, |event| {
                    let _ = tx.send(event);
                    ctx_clone.request_repaint();
                });
            }));
            if let Err(err) = result {
                let reason = err.downcast_ref::<String>().map(String::as_str)
                    .or_else(|| err.downcast_ref::<&str>().copied()).unwrap_or("未知错误");
                let message = format!("导出线程异常退出：{reason}");
                log.finish(Some(&message));
                let _ = tx.send(BatchEvent::ConnectionError { message });
                ctx_clone.request_repaint();
            }
        });
        if let Err(err) = worker {
            let message = format!("无法启动导出线程：{err}");
            if let Some(handle) = self.export_log.take() {
                handle.interrupt(&message);
            }
            self.export_rx = None;
            self.exporting = false;
            self.notices.push(NoticeDialog {
                title: "导出中断".into(), summary: message, details: String::new(), is_error: true,
            });
        }
    }

    fn poll_export_events(&mut self) {
        let mut finished = false;
        let mut events = Vec::new();
        if let Some(rx) = &self.export_rx {
            while let Ok(ev) = rx.try_recv() {
                events.push(ev);
            }
        }
        if let Some(message) = self.export_log.as_ref().and_then(LogHandle::take_warning) {
            self.notices.push(NoticeDialog {
                title: "导出日志异常".into(),
                summary: message,
                details: "日志异常不会阻止文件导出。".into(),
                is_error: true,
            });
        }
        for ev in events {
            match ev {
                BatchEvent::Started { total, target_label } => {
                    self.export_progress = (0, total);
                    self.export_target_label = target_label;
                    self.export_restart_reason.clear();
                }
                BatchEvent::RestartingPs { reason } => {
                    self.export_restart_reason = reason;
                }
                BatchEvent::FileDone { index, result } => {
                    self.export_restart_reason.clear();
                    self.export_progress.0 = (index + 1).min(self.export_progress.1);
                    if let Some(item) = self.items.get_mut(index) {
                        if result.skipped_enlargement {
                            item.status_prefix = "SKIP_ENLARGE".to_string();
                            item.tooltip = result.message;
                        } else if result.skipped_boundary {
                            item.status_prefix = "SKIP_BOUNDARY".to_string();
                            item.tooltip = result.message;
                        } else if result.ok {
                            item.tooltip = if result.main_type == "size_only" {
                                "SIZE 已按画布缩放，保留分层。".to_string()
                            } else {
                                String::new()
                            };
                            item.status_prefix = match result.main_type.as_str() {
                                "main_set" => "OK_SET".to_string(),
                                "anyone_set" => "OK_ANY".to_string(),
                                "main_layer" => "OK_LAYER".to_string(),
                                _ => "OK_SET".to_string(),
                            };
                        } else if result.main_type == "not_main" {
                            item.status_prefix = "FAIL_NOMAIN".to_string();
                            item.tooltip = result.message;
                        } else {
                            item.status_prefix = "FAIL_ERR".to_string();
                            item.tooltip = result.message;
                        }
                    }
                }
                BatchEvent::ConnectionError { message } => {
                    finished = true;
                    self.notices.push(NoticeDialog {
                        title: "导出中断".to_string(),
                        summary: message,
                        details: format!("已收到 {}/{} 份结果。点击底部“日志”查看本批详情。",
                            self.export_progress.0, self.export_progress.1),
                        is_error: true,
                    });
                }
                BatchEvent::Finished {
                    skipped_enlargement,
                    skipped_boundary,
                    unexpected_errors,
                    restarts: _,
                    open_dir,
                    ..
                } => {
                    finished = true;
                    self.export_restart_reason.clear();
                    if let Some(dir) = open_dir {
                        open_folder_in_explorer(&dir);
                    }
                    if !skipped_enlargement.is_empty() {
                        self.notices.push(NoticeDialog {
                            title: "已跳过需要放大的文件".to_string(),
                            summary: format!(
                                "{} 个文件需要放大，已跳过且未导出。",
                                skipped_enlargement.len()
                            ),
                            details: skipped_enlargement.join("\n\n"),
                            is_error: false,
                        });
                    }
                    if !skipped_boundary.is_empty() {
                        self.notices.push(NoticeDialog {
                            title: "边界检查失败".to_string(),
                            summary: format!(
                                "{} 个文件无法确认主体或尺寸图的可见内容，已跳过且未导出。",
                                skipped_boundary.len()
                            ),
                            details: skipped_boundary.join("\n\n"),
                            is_error: true,
                        });
                    }
                    if !unexpected_errors.is_empty() {
                        self.notices.push(NoticeDialog {
                            title: "部分文件导出异常".to_string(),
                            summary: format!("{} 个文件导出过程中发生错误。", unexpected_errors.len()),
                            details: unexpected_errors.join("\n\n"),
                            is_error: true,
                        });
                    }
                }
            }
        }
        if finished {
            self.exporting = false;
            self.export_rx = None;
            self.export_log = None;
            self.refresh_com(None);
        }
    }

    fn handle_dropped_files(&mut self, ctx: &Context) {
        if self.exporting {
            return;
        }
        let dropped: Vec<PathBuf> = ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .filter_map(|f| f.path.clone())
                .collect()
        });
        if !dropped.is_empty() {
            let previous_sharpen: std::collections::HashMap<String, Option<i32>> = self
                .items
                .iter()
                .map(|it| (it.source_path.to_string_lossy().to_lowercase(), it.sharpen_override))
                .collect();
            let mut next = collect_dropped(&dropped, self.settings.traverse);
            for item in &mut next {
                if let Some(&ov) = previous_sharpen.get(&item.source_path.to_string_lossy().to_lowercase()) {
                    item.sharpen_override = ov;
                }
            }
            self.items = next;
            self.selected_rows.clear();
        }
    }

    fn delete_selected_items(&mut self) {
        if self.selected_rows.is_empty() {
            return;
        }
        let to_remove = self.selected_rows.clone();
        let mut idx = 0usize;
        self.items.retain(|_| {
            let keep = !to_remove.contains(&idx);
            idx += 1;
            keep
        });
        self.selected_rows.clear();
        self.last_clicked_row = None;
    }

    fn adjust_selected_sharpen(&mut self, delta: i32) {
        for &row in &self.selected_rows {
            if let Some(item) = self.items.get_mut(row) {
                let cur = item.sharpen_override.unwrap_or(0);
                item.sharpen_override = Some((cur + delta).clamp(0, 3));
            }
        }
    }

    fn footer_ps_status(&self) -> (String, Color32) {
        let default_item = self.com_status.as_ref().and_then(|s| s.default.as_ref());
        let default_path = default_item.map(|d| d.path.as_str()).unwrap_or("");
        if self.running_ps.len() == 1 {
            let inst = &self.running_ps[0];
            let label = format_label(&inst.name, &inst.version);
            if inst.integrity_mismatch {
                return (format!("PS: {label} · 权限不匹配"), Color32::from_rgb(196, 52, 42));
            }
            if !default_path.is_empty() && !inst.path.eq_ignore_ascii_case(default_path) {
                return (
                    format!("PS: {label}（运行中·优先连接）"),
                    Color32::from_rgb(0, 102, 196),
                );
            }
            return (format!("PS: {label} · 已就绪"), Color32::from_rgb(26, 128, 56));
        }
        if self.running_ps.len() > 1 {
            return (
                format!("PS: 检测到 {} 个运行中实例", self.running_ps.len()),
                Color32::from_rgb(184, 110, 16),
            );
        }
        match default_item {
            Some(d) => (
                format!("默认 PS: {}（未运行）", format_install_label(Some(d))),
                Color32::from_rgb(95, 95, 95),
            ),
            None => ("未检测到 Photoshop COM".to_string(), Color32::from_rgb(196, 52, 42)),
        }
    }

    fn draw_options_modal(&mut self, ctx: &Context) {
        if !self.show_options_window {
            return;
        }
        let mut open = self.show_options_window;
        egui::Window::new("选项")
            .open(&mut open)
            .resizable(false)
            .collapsible(false)
            .default_width(352.0)
            .show(ctx, |ui| {
                ui.set_min_width(336.0);
                ui.set_max_width(352.0);
                ScrollArea::vertical().max_height(430.0).show(ui, |ui| {
                let mode_text = if self.settings.permissive {
                    "当前：宽容模式（点击切回正常模式）"
                } else {
                    "当前：正常模式（点击切换宽容模式）"
                };
                if classic_button(ui, mode_text, Vec2::new(ui.available_width(), 26.0), None, false)
                    .on_hover_text("除非必要，不要使用宽容模式")
                    .clicked()
                {
                    self.settings.permissive = !self.settings.permissive;
                    self.mark_dirty();
                }
                ui.add_space(2.0);
                if classic_checkbox(ui, &mut self.settings.close_document, "导出后自动关闭原稿（不保存更改）", None) {
                    self.mark_dirty();
                }
                ui.add_space(2.0);
                ui.add_enabled_ui(self.settings.close_document, |ui| {
                    if classic_checkbox(ui, &mut self.settings.resume_after_ps_exit, "PS 退出后自动启动并续导（默认开启）", None) {
                        self.mark_dirty();
                    }
                });
                ui.small("仅限空会话开始的批次。手动退出也会触发，结果未知的文件不重试。");
                if classic_checkbox(ui, &mut self.settings.allow_ps_restart, "允许导出工具主动重启 PS（默认关闭）", None) {
                    self.mark_dirty();
                }
                ui.add_enabled_ui(self.settings.allow_ps_restart && self.settings.close_document, |ui| {
                    ui.horizontal(|ui| {
                        ui.label("每导出");
                        if classic_line_edit(
                            ui,
                            &mut self.restart_n_text,
                            46.0,
                            "设为 0 关闭定期重启；默认 25。仅在 PS 无其他打开文档时自动安全重启。",
                        ) {
                            self.restart_n_text.retain(|c| c.is_ascii_digit());
                            self.mark_dirty();
                        }
                        ui.label("个文件自动安全重启 PS（0=关）");
                    });
                    if classic_checkbox(
                        ui,
                        &mut self.settings.auto_restart_on_issue,
                        "写出失败 / 内存过高 / 连续卡顿时自动重启续导",
                        None,
                    ) {
                        self.mark_dirty();
                    }
                });

                ui.add_space(6.0);
                ui.separator();
                ui.add_space(4.0);

                ui.label(RichText::new("PS 内置动作面板（UXP，支持一次撤销）").strong());
                ui.add_space(2.0);
                let (uxp_label, uxp_col) = if !self.uxp_status.installed {
                    ("未安装（仍可使用顶部「导入动作 .atn」）".to_string(), Color32::from_rgb(105, 105, 105))
                } else if self.uxp_status.matches_builtin
                    && (self.uxp_status.index_state == "registered" || self.uxp_status.index_state == "directory")
                {
                    (
                        format!("已安装 v{}（已就绪，PS 菜单「增效工具」打开）", self.uxp_status.installed_version),
                        Color32::from_rgb(26, 128, 56),
                    )
                } else {
                    (
                        format!(
                            "已安装 v{}（可更新至 v{} 或修复登记）",
                            self.uxp_status.installed_version, UXP_BUILTIN_VERSION
                        ),
                        Color32::from_rgb(184, 110, 16),
                    )
                };
                ui.add(egui::Label::new(RichText::new(uxp_label).small().color(uxp_col)).wrap());
                ui.add_space(3.0);
                ui.horizontal_wrapped(|ui| {
                    let install_text = if self.uxp_status.installed {
                        "更新 / 重装 UXP 面板"
                    } else {
                        "一键安装 PS 面板 (UXP)"
                    };
                    if classic_button(ui, install_text, Vec2::new(152.0, 24.0), None, true).clicked() {
                        match self.uxp_installer.install() {
                            Ok(msg) => {
                                self.uxp_status = self.uxp_installer.status();
                                self.uxp_tip = msg;
                                self.uxp_tip_ok = Some(true);
                            }
                            Err(err) => {
                                self.uxp_tip = err;
                                self.uxp_tip_ok = Some(false);
                            }
                        }
                    }
                    ui.add_enabled_ui(self.uxp_status.installed, |ui| {
                        if classic_button(ui, "卸载", Vec2::new(54.0, 24.0), None, false).clicked() {
                            match self.uxp_installer.uninstall() {
                                Ok(msg) => {
                                    self.uxp_status = self.uxp_installer.status();
                                    self.uxp_tip = msg;
                                    self.uxp_tip_ok = Some(true);
                                }
                                Err(err) => {
                                    self.uxp_tip = err;
                                    self.uxp_tip_ok = Some(false);
                                }
                            }
                        }
                    });
                    if classic_button(ui, "刷新", Vec2::new(50.0, 24.0), None, false).clicked() {
                        self.uxp_status = self.uxp_installer.status();
                    }
                });
                let uxp_tip_col = match self.uxp_tip_ok {
                    Some(true) => Color32::from_rgb(26, 128, 56),
                    Some(false) => Color32::from_rgb(196, 52, 42),
                    None => Color32::from_rgb(105, 105, 105),
                };
                ui.add(egui::Label::new(RichText::new(&self.uxp_tip).small().color(uxp_tip_col)).wrap());

                ui.add_space(6.0);
                ui.separator();
                ui.add_space(4.0);

                ui.label(RichText::new("Photoshop 默认版本（COM）").strong());
                ui.add_space(2.0);

                let default_item = self.com_status.as_ref().and_then(|s| s.default.as_ref());
                let default_text = match default_item {
                    Some(d) => match &d.id {
                        Some(id) => format!("{} ({id})", format_install_label(Some(d))),
                        None => format_install_label(Some(d)),
                    },
                    None => "未检测到".to_string(),
                };
                let default_path = default_item.map(|d| d.path.clone()).unwrap_or_default();

                ui.horizontal(|ui| {
                    ui.label("当前默认：");
                    let resp = ui.add(egui::Label::new(RichText::new(&default_text).strong()).wrap());
                    if !default_path.is_empty() {
                        resp.on_hover_text(&default_path);
                    }
                });

                let (foot_text, foot_color) = self.footer_ps_status();
                ui.add(egui::Label::new(RichText::new(foot_text).small().color(foot_color)).wrap());

                ui.add_space(2.0);
                let versions = self
                    .com_status
                    .as_ref()
                    .map(|s| s.versions.clone())
                    .unwrap_or_default();
                let running_paths: BTreeSet<String> =
                    self.running_ps.iter().map(|r| r.path.to_lowercase()).collect();
                let selected_text = versions
                    .iter()
                    .find(|v| v.id == self.selected_com_id && self.selected_com_id.is_some())
                    .or_else(|| versions.first())
                    .map(|v| format_version_entry(v, &default_path, &running_paths))
                    .unwrap_or_else(|| "未检测到 Photoshop".to_string());

                egui::ComboBox::from_id_salt("opt_ps_com_combo")
                    .width(ui.available_width())
                    .truncate()
                    .selected_text(&selected_text)
                    .show_ui(ui, |ui| {
                        for item in &versions {
                            let label = format_version_entry(item, &default_path, &running_paths);
                            let is_sel = self.selected_com_id.is_some() && self.selected_com_id == item.id;
                            let resp = ui.selectable_label(is_sel, label);
                            if !item.path.is_empty() {
                                resp.clone().on_hover_text(&item.path);
                            }
                            if resp.clicked() {
                                self.selected_com_id = item.id.clone();
                            }
                        }
                    });

                ui.add_space(4.0);
                ui.horizontal_wrapped(|ui| {
                    if classic_button(ui, "刷新", Vec2::new(50.0, 24.0), None, false).clicked() {
                        self.refresh_com(None);
                    }
                    let can_switch = self.selected_com_id.is_some();
                    ui.add_enabled_ui(can_switch, |ui| {
                        if classic_button(ui, "设为默认", Vec2::new(72.0, 24.0), None, true).clicked() {
                            if let Some(choice) = self.selected_com_id.clone() {
                                match self.com_manager.switch(&choice) {
                                    Ok((_, msg)) => self.refresh_com(Some((msg, Some(true)))),
                                    Err(err) => {
                                        self.refresh_com(Some((format!("切换失败：{err}"), Some(false))));
                                        self.notices.push(NoticeDialog {
                                            title: "切换默认 Photoshop 失败".to_string(),
                                            summary: err,
                                            details: String::new(),
                                            is_error: true,
                                        });
                                    }
                                }
                            }
                        }
                    });
                    let can_restore = self.com_status.as_ref().map(|s| s.can_restore).unwrap_or(false);
                    ui.add_enabled_ui(can_restore, |ui| {
                        if classic_button(ui, "恢复原设置", Vec2::new(82.0, 24.0), None, false).clicked() {
                            match self.com_manager.restore() {
                                Ok((_, msg)) => self.refresh_com(Some((msg, Some(true)))),
                                Err(err) => {
                                    self.refresh_com(Some((format!("恢复失败：{err}"), Some(false))));
                                    self.notices.push(NoticeDialog {
                                        title: "恢复原设置失败".to_string(),
                                        summary: err,
                                        details: String::new(),
                                        is_error: true,
                                    });
                                }
                            }
                        }
                    });
                    if classic_button(ui, "测试连接", Vec2::new(72.0, 24.0), None, false)
                        .on_hover_text("只读检查 Photoshop COM 连通性与权限状态，不会关闭 Photoshop")
                        .clicked()
                    {
                        self.run_connection_test(true);
                    }
                });

                let tip_color = match self.com_tip_ok {
                    Some(true) => Color32::from_rgb(26, 128, 56),
                    Some(false) => Color32::from_rgb(196, 52, 42),
                    None => Color32::from_rgb(105, 105, 105),
                };
                ui.add(egui::Label::new(RichText::new(&self.com_tip).small().color(tip_color)).wrap());

                if !is_current_process_elevated() {
                    ui.add_space(4.0);
                    ui.separator();
                    ui.add_space(2.0);
                    let has_mismatch = self.running_ps.iter().any(|r| r.integrity_mismatch);
                    if classic_button(
                        ui,
                        "以管理员身份重启本程序",
                        Vec2::new(ui.available_width(), 24.0),
                        None,
                        false,
                    )
                    .on_hover_text("仅在 Photoshop 被固定为管理员权限运行时使用；注意管理员窗口受 Windows 限制，无法从普通文件夹直接拖入文件。")
                    .clicked()
                    {
                        match relaunch_elevated() {
                            Ok(()) => std::process::exit(0),
                            Err(err) => self.notices.push(NoticeDialog {
                                title: "提权重启失败".to_string(),
                                summary: err,
                                details: String::new(),
                                is_error: true,
                            }),
                        }
                    }
                    if has_mismatch {
                        ui.add(
                            egui::Label::new(
                                RichText::new("检测到 Photoshop 权限更高：建议优先以普通权限重启 PS，或点击上方按钮对齐权限。")
                                    .small()
                                    .color(Color32::from_rgb(196, 52, 42)),
                            )
                            .wrap(),
                        );
                    }
                }
                });
            });
        self.show_options_window = open;
    }

    fn draw_modals(&mut self, ctx: &Context) {
        self.draw_options_modal(ctx);

        if self.show_tip_window {
            if self.tip_texture.is_none() {
                if let Ok(img) = image::load_from_memory(TIP_PNG) {
                    let rgba = img.to_rgba8();
                    let size = [rgba.width() as usize, rgba.height() as usize];
                    let color = ColorImage::from_rgba_unmultiplied(size, rgba.as_raw());
                    self.tip_texture = Some(ctx.load_texture("tip_img", color, TextureOptions::LINEAR));
                }
            }
            let tip_viewport_id = egui::ViewportId::from_hash_of("tip_viewer_viewport");
            let mut close_tip = false;
            ctx.show_viewport_immediate(
                tip_viewport_id,
                egui::ViewportBuilder::default()
                    .with_title("PSD/PSB/TIFF文件图层结构说明")
                    .with_inner_size([1120.0, 740.0])
                    .with_min_inner_size([640.0, 480.0]),
                |ctx, _class| {
                    if ctx.input(|i| i.viewport().close_requested()) {
                        close_tip = true;
                    }
                    egui::CentralPanel::default().show(ctx, |ui| {
                        if let Some(tex) = &self.tip_texture {
                            ScrollArea::both().auto_shrink([false, false]).show(ui, |ui| {
                                let avail = ui.available_width().max(600.0);
                                let sz = tex.size_vec2();
                                let scale = (avail / sz.x).min(1.0);
                                ui.image((tex.id(), Vec2::new(sz.x * scale, sz.y * scale)));
                            });
                        } else {
                            ui.label("无法加载说明图片。");
                        }
                    });
                },
            );
            if close_tip {
                self.show_tip_window = false;
            }
        }

        if self.confirm_import_atn {
            let mut clear = false;
            egui::Window::new("导入PS动作")
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .show(ctx, |ui| {
                    ui.label("导入初始化MAIN动作到PS里（PS内打开动作面板）？");
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        if classic_button(ui, "确定", Vec2::new(68.0, 24.0), None, true).clicked() {
                            match load_embedded_atn(&self.com_manager) {
                                Ok(()) => self.notices.push(NoticeDialog {
                                    title: "导入PS动作".to_string(),
                                    summary: "已导入初始化 MAIN 动作到 Photoshop。".to_string(),
                                    details: String::new(),
                                    is_error: false,
                                }),
                                Err(err) => self.notices.push(NoticeDialog {
                                    title: "导入PS动作失败".to_string(),
                                    summary: err,
                                    details: String::new(),
                                    is_error: true,
                                }),
                            }
                            clear = true;
                        }
                        if classic_button(ui, "取消", Vec2::new(68.0, 24.0), None, false).clicked() {
                            clear = true;
                        }
                    });
                });
            if clear {
                self.confirm_import_atn = false;
            }
        }

        if let Some(dialog) = self.notices.first().cloned() {
            let mut dismiss = false;
            egui::Window::new(&dialog.title)
                .collapsible(false)
                .default_width(340.0)
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .show(ctx, |ui| {
                    let color = if dialog.is_error {
                        Color32::from_rgb(196, 52, 42)
                    } else {
                        ui.visuals().text_color()
                    };
                    ui.add(egui::Label::new(RichText::new(&dialog.summary).color(color)).wrap());
                    if !dialog.details.is_empty() {
                        ui.add_space(6.0);
                        ScrollArea::vertical().max_height(180.0).show(ui, |ui| {
                            let mut text = dialog.details.clone();
                            ui.add(
                                egui::TextEdit::multiline(&mut text)
                                    .desired_width(f32::INFINITY)
                                    .interactive(false),
                            );
                        });
                    }
                    ui.add_space(6.0);
                    if classic_button(ui, "确定", Vec2::new(68.0, 24.0), None, true).clicked() {
                        dismiss = true;
                    }
                });
            if dismiss {
                self.notices.remove(0);
            }
        }
    }
}

impl eframe::App for ExportApp {
    fn update(&mut self, ctx: &Context, _frame: &mut eframe::Frame) {
        self.poll_export_events();
        if let Some(log) = &self.export_log {
            log.note_wait();
            ctx.request_repaint_after(Duration::from_secs(1));
        }
        self.handle_dropped_files(ctx);

        if let Some(since) = self.dirty_since {
            if since.elapsed() >= Duration::from_millis(400) {
                self.persist_now();
            } else {
                ctx.request_repaint_after(Duration::from_millis(120));
            }
        }

        let panel_frame = egui::Frame::none()
            .fill(Color32::from_rgb(240, 240, 240))
            .inner_margin(egui::Margin::same(8.0));

        egui::CentralPanel::default().frame(panel_frame).show(ctx, |ui| {
            let full_w = ui.available_width();
            let permissive = self.settings.permissive;

            // Row 1: ⚠️ 包含子文件夹 | 📝 导入动作 | 📘 说明 | ⚙️
            ui.add_enabled_ui(!self.exporting, |ui| {
                ui.horizontal(|ui| {
                    ui.add_enabled_ui(!permissive, |ui| {
                        if classic_checkbox(
                            ui,
                            &mut self.settings.traverse,
                            "包含子文件夹",
                            Some(IconKind::Warning),
                        ) {
                            self.mark_dirty();
                        }
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if classic_button(ui, "", Vec2::new(26.0, 24.0), Some(IconKind::Gear), false)
                            .on_hover_text("选项：PS 面板安装、自动重启保护、默认 Photoshop 版本与模式")
                            .clicked()
                        {
                            self.refresh_com(None);
                            self.uxp_status = self.uxp_installer.status();
                            self.show_options_window = true;
                        }
                        if classic_button(ui, "说明", Vec2::new(56.0, 24.0), Some(IconKind::Book), false)
                            .clicked()
                        {
                            self.show_tip_window = true;
                        }
                        if classic_button(ui, "导入动作", Vec2::new(82.0, 24.0), Some(IconKind::ActionDoc), false)
                            .on_hover_text("写入初始化MAIN动作（PS内打开动作面板）")
                            .clicked()
                        {
                            self.confirm_import_atn = true;
                        }
                    });
                });

                ui.add_space(5.0);

                // Row 2: 📂 选取文件夹
                if classic_button(
                    ui,
                    "选取文件夹",
                    Vec2::new(full_w, 26.0),
                    Some(IconKind::Folder),
                    false,
                )
                .clicked()
                {
                    if let Some(folder) = rfd::FileDialog::new().pick_folder() {
                        self.items = collect_folder(&folder, self.settings.traverse);
                        self.selected_rows.clear();
                    }
                }

                ui.add_space(5.0);

                // Row 3: [Ps] 选PSB/PSD/TIFF文件 + [+]
                ui.horizontal(|ui| {
                    let add_w = 28.0;
                    let spacing = ui.spacing().item_spacing.x;
                    let main_w = (full_w - add_w - spacing).max(120.0);
                    if classic_button(
                        ui,
                        "选PSB/PSD/TIFF文件",
                        Vec2::new(main_w, 26.0),
                        Some(IconKind::PsFile),
                        false,
                    )
                    .clicked()
                    {
                        if let Some(files) = rfd::FileDialog::new()
                            .add_filter("Images", &["psd", "psb", "tif", "tiff"])
                            .pick_files()
                        {
                            self.items = deduplicate(
                                files
                                    .into_iter()
                                    .map(|p| {
                                        let d = default_export_dir_for_file(&p);
                                        ExportItem::new(p, d)
                                    })
                                    .collect(),
                            );
                            self.selected_rows.clear();
                        }
                    }
                    if classic_button(ui, "", Vec2::new(add_w, 26.0), Some(IconKind::Plus), false)
                        .on_hover_text("添加更多文件")
                        .clicked()
                    {
                        if let Some(files) = rfd::FileDialog::new()
                            .add_filter("Images", &["psd", "psb", "tif", "tiff"])
                            .pick_files()
                        {
                            for p in files {
                                let d = default_export_dir_for_file(&p);
                                self.items.push(ExportItem::new(p, d));
                            }
                            let list = std::mem::take(&mut self.items);
                            self.items = deduplicate(list);
                        }
                    }
                });
            });

            ui.add_space(5.0);

            // Row 4: White bordered file list
            let bottom_rows_h = 114.0;
            let list_h = (ui.available_height() - bottom_rows_h).max(120.0);
            let mut delete_req = false;
            let mut sharpen_delta = 0i32;

            egui::Frame::none()
                .fill(Color32::WHITE)
                .stroke(Stroke::new(1.0_f32, Color32::from_rgb(140, 140, 140)))
                .rounding(Rounding::same(2.0))
                .inner_margin(egui::Margin::same(4.0))
                .show(ui, |ui| {
                    let inner_w = (full_w - 10.0).max(200.0);
                    ui.set_min_width(inner_w);
                    ui.set_max_width(inner_w);
                    ScrollArea::both()
                        .id_salt("list_psd_scroll")
                        .auto_shrink([false, false])
                        .max_height((list_h - 10.0).max(80.0))
                        .show(ui, |ui| {
                            if self.items.is_empty() {
                                ui.add_space(((list_h - 40.0) * 0.4).max(12.0));
                                ui.vertical_centered(|ui| {
                                    ui.label(
                                        RichText::new("拖入 PSD / PSB / TIFF 文件或文件夹")
                                            .small()
                                            .color(Color32::from_rgb(135, 135, 135)),
                                    );
                                });
                                return;
                            }
                            let modifiers = ui.input(|i| i.modifiers);
                            for idx in 0..self.items.len() {
                                let selected = self.selected_rows.contains(&idx);
                                let status = self.items[idx].status_prefix.clone();
                                let path_str = self.items[idx]
                                    .source_path
                                    .to_string_lossy()
                                    .replace('\\', "/");
                                let sharpen_count = self.items[idx].sharpen_override.unwrap_or(0).max(0) as usize;
                                let tooltip = self.items[idx].tooltip.clone();

                                let resp = draw_file_row(
                                    ui,
                                    &status,
                                    &path_str,
                                    sharpen_count,
                                    selected,
                                    inner_w - 4.0,
                                );
                                if !tooltip.is_empty() {
                                    resp.clone().on_hover_text(tooltip);
                                }
                                if resp.clicked() && !self.exporting {
                                    if modifiers.shift {
                                        if let Some(anchor) = self.last_clicked_row {
                                            let (a, b) = if anchor <= idx { (anchor, idx) } else { (idx, anchor) };
                                            for r in a..=b {
                                                self.selected_rows.insert(r);
                                            }
                                        } else {
                                            self.selected_rows.insert(idx);
                                        }
                                    } else if modifiers.ctrl {
                                        if selected {
                                            self.selected_rows.remove(&idx);
                                        } else {
                                            self.selected_rows.insert(idx);
                                        }
                                    } else {
                                        self.selected_rows.clear();
                                        self.selected_rows.insert(idx);
                                    }
                                    self.last_clicked_row = Some(idx);
                                }
                                if !self.exporting {
                                    resp.context_menu(|ui| {
                                        if !self.selected_rows.contains(&idx) {
                                            self.selected_rows.clear();
                                            self.selected_rows.insert(idx);
                                        }
                                        if ui.button("删除路径").clicked() {
                                            delete_req = true;
                                            ui.close_menu();
                                        }
                                        if ui.button("▲ 附加1层高反差").clicked() {
                                            sharpen_delta = 1;
                                            ui.close_menu();
                                        }
                                        if ui.button("▼ 减去1层高反差").clicked() {
                                            sharpen_delta = -1;
                                            ui.close_menu();
                                        }
                                    });
                                }
                            }
                        });
                });

            if delete_req {
                self.delete_selected_items();
            }
            if sharpen_delta != 0 {
                self.adjust_selected_sharpen(sharpen_delta);
            }

            ui.add_space(6.0);

            // Row 5: 输出宽高 [1500]  内边距 [10]
            let mut changed = false;
            ui.add_enabled_ui(!self.exporting && !permissive, |ui| {
                ui.horizontal(|ui| {
                    let field_w = ((full_w - 122.0) * 0.5).max(64.0);
                    ui.label("输出宽高");
                    if classic_line_edit(ui, &mut self.size_text, field_w, "范围：1500-10000（默认：1500）") {
                        self.size_text.retain(|c| c.is_ascii_digit());
                        changed = true;
                    }
                    ui.add_space(4.0);
                    ui.label("内边距");
                    if classic_line_edit(ui, &mut self.padding_text, field_w, "范围：0-200（默认：10）") {
                        self.padding_text.retain(|c| c.is_ascii_digit());
                        changed = true;
                    }
                });

                ui.add_space(4.0);

                // Row 6: 转换成sRGB配置 | 压缩(不包括SIZE) | 缩小原图尺寸
                ui.horizontal_wrapped(|ui| {
                    if classic_checkbox(ui, &mut self.settings.srgb, "转换成sRGB配置", None) {
                        changed = true;
                    }
                    let compress_box = classic_checkbox_resp(ui, &mut self.settings.compress, "压缩(不包括SIZE)", None);
                    if compress_box.1 {
                        changed = true;
                    }
                    compress_box.0.on_hover_text(COMPRESS_TOOLTIP);

                    let shrink_box = classic_checkbox_resp(ui, &mut self.settings.shrink_source, "缩小原图尺寸", None);
                    if shrink_box.1 {
                        changed = true;
                    }
                    shrink_box.0.on_hover_text(SHRINK_TOOLTIP);
                });
            });

            ui.add_space(5.0);

            // Row 7: 导出格式 [✓]JPG [✓]TIFF  [ 导出 ]
            ui.horizontal(|ui| {
                ui.add_enabled_ui(!self.exporting && !permissive, |ui| {
                    ui.label("导出格式");
                    if classic_checkbox(ui, &mut self.settings.jpg, "JPG", None) {
                        changed = true;
                    }
                    if classic_checkbox(ui, &mut self.settings.tiff, "TIFF", None) {
                        changed = true;
                    }
                });
                let btn_w = ui.available_width().max(84.0);
                if self.exporting {
                    let (done, total) = self.export_progress;
                    let frac = if total > 0 { done as f32 / total as f32 } else { 0.0 };
                    let text = if self.export_restart_reason.is_empty() {
                        format!("导出中 {done}/{total}")
                    } else {
                        format!("重启PS续导 {done}/{total}")
                    };
                    let bar = ui.add_sized(
                        [btn_w, 26.0],
                        egui::ProgressBar::new(frac).text(text).animate(true),
                    );
                    if !self.export_restart_reason.is_empty() {
                        bar.on_hover_text(&self.export_restart_reason);
                    }
                } else {
                    let label = if permissive { "导出(宽容)" } else { "导出" };
                    if classic_button(ui, label, Vec2::new(btn_w, 26.0), Some(IconKind::Export), true).clicked() {
                        self.start_export(ctx);
                    }
                }
            });

            if changed {
                self.mark_dirty();
            }

            ui.add_space(4.0);
            // Row 8: Subtle 1-line PS COM status bar
            ui.horizontal(|ui| {
                let (ps_text, ps_color) = self.footer_ps_status();
                ui.add_sized(
                    [(ui.available_width() - 115.0).max(20.0), 20.0],
                    egui::Label::new(RichText::new(ps_text).small().color(ps_color))
                        .truncate(),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.add_enabled_ui(!self.exporting, |ui| {
                        if classic_button(ui, "切换PS", Vec2::new(54.0, 20.0), None, false).clicked() {
                            self.refresh_com(None);
                            self.uxp_status = self.uxp_installer.status();
                            self.show_options_window = true;
                        }
                    });
                    if classic_button(ui, "日志", Vec2::new(40.0, 20.0), None, false)
                        .on_hover_text(format!("打开桌面上的「{}」\n仅异常批次保留日志", log::FOLDER))
                        .clicked()
                    {
                        self.open_export_logs();
                    }
                });
            });
        });

        self.draw_modals(ctx);
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        if let Some(handle) = &self.export_log {
            handle.interrupt("导出程序在批次结束前退出，尚未收到结果的文件状态未知。");
        }
        self.persist_now();
    }
}

/// Crisp classic Windows button with explicit 1px border and optional colored vector icon.
fn classic_button(
    ui: &mut egui::Ui,
    text: &str,
    size: Vec2,
    icon: Option<IconKind>,
    primary: bool,
) -> Response {
    let enabled = ui.is_enabled();
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (rect, response) = ui.allocate_exact_size(size, sense);

    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        let (fill, stroke_col, text_col) = if !enabled {
            (
                Color32::from_rgb(232, 232, 232),
                Color32::from_rgb(195, 195, 195),
                Color32::from_rgb(145, 145, 145),
            )
        } else if primary {
            if response.is_pointer_button_down_on() {
                (
                    Color32::from_rgb(0, 92, 168),
                    Color32::from_rgb(0, 74, 138),
                    Color32::WHITE,
                )
            } else if response.hovered() {
                (
                    Color32::from_rgb(16, 132, 224),
                    Color32::from_rgb(0, 102, 184),
                    Color32::WHITE,
                )
            } else {
                (
                    Color32::from_rgb(0, 120, 212),
                    Color32::from_rgb(0, 98, 178),
                    Color32::WHITE,
                )
            }
        } else if response.is_pointer_button_down_on() {
            (
                Color32::from_rgb(204, 228, 247),
                Color32::from_rgb(0, 84, 153),
                Color32::BLACK,
            )
        } else if response.hovered() {
            (
                Color32::from_rgb(229, 241, 251),
                Color32::from_rgb(0, 120, 215),
                Color32::from_rgb(16, 16, 16),
            )
        } else {
            (
                Color32::from_rgb(252, 252, 252),
                Color32::from_rgb(165, 165, 165),
                Color32::from_rgb(28, 28, 28),
            )
        };

        painter.rect(
            rect,
            Rounding::same(3.0),
            fill,
            Stroke::new(1.0_f32, stroke_col),
        );

        let font_id = if size.y <= 21.0 {
            FontId::proportional(11.0)
        } else {
            FontId::proportional(12.5)
        };
        let galley = if text.is_empty() {
            None
        } else {
            Some(painter.layout_no_wrap(text.to_string(), font_id, text_col))
        };

        let icon_sz = 13.0;
        let gap = if icon.is_some() && galley.is_some() { 5.0 } else { 0.0 };
        let text_w = galley.as_ref().map(|g| g.size().x).unwrap_or(0.0);
        let content_w = (if icon.is_some() { icon_sz } else { 0.0 }) + gap + text_w;
        let mut cur_x = rect.center().x - content_w * 0.5;

        if let Some(kind) = icon {
            let icon_rect = Rect::from_center_size(
                Pos2::new(cur_x + icon_sz * 0.5, rect.center().y),
                Vec2::splat(icon_sz),
            );
            paint_icon(painter, icon_rect, kind, enabled, primary);
            cur_x += icon_sz + gap;
        }
        if let Some(g) = galley {
            let text_pos = Pos2::new(cur_x, rect.center().y - g.size().y * 0.5);
            painter.galley(text_pos, g, text_col);
        }
    }
    response
}

/// Crisp classic Windows checkbox with unmistakable 1px bordered white box and optional icon.
fn classic_checkbox(
    ui: &mut egui::Ui,
    checked: &mut bool,
    text: &str,
    icon: Option<IconKind>,
) -> bool {
    classic_checkbox_resp(ui, checked, text, icon).1
}

fn classic_checkbox_resp(
    ui: &mut egui::Ui,
    checked: &mut bool,
    text: &str,
    icon: Option<IconKind>,
) -> (Response, bool) {
    let enabled = ui.is_enabled();
    let font_id = FontId::proportional(12.5);
    let text_col = if enabled {
        Color32::from_rgb(28, 28, 28)
    } else {
        Color32::from_rgb(145, 145, 145)
    };
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_string(), font_id, text_col);
    let box_sz = 14.0;
    let icon_sz = if icon.is_some() { 13.0 } else { 0.0 };
    let icon_gap = if icon.is_some() { 3.0 } else { 0.0 };
    let total_w = box_sz + 5.0 + icon_sz + icon_gap + galley.size().x + 2.0;
    let total_h = 20.0;

    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (rect, response) = ui.allocate_exact_size(Vec2::new(total_w, total_h), sense);
    let mut changed = false;
    if enabled && response.clicked() {
        *checked = !*checked;
        changed = true;
    }

    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        let box_rect = Rect::from_min_size(
            Pos2::new(rect.min.x, rect.center().y - box_sz * 0.5),
            Vec2::splat(box_sz),
        );
        let (bg, border) = if !enabled {
            (
                Color32::from_rgb(236, 236, 236),
                Color32::from_rgb(180, 180, 180),
            )
        } else if *checked {
            if response.hovered() {
                (Color32::from_rgb(16, 132, 224), Color32::from_rgb(0, 96, 175))
            } else {
                (Color32::from_rgb(0, 120, 212), Color32::from_rgb(0, 98, 178))
            }
        } else if response.hovered() {
            (Color32::from_rgb(238, 246, 255), Color32::from_rgb(0, 120, 215))
        } else {
            (Color32::WHITE, Color32::from_rgb(118, 118, 118))
        };

        painter.rect(box_rect, Rounding::same(2.0), bg, Stroke::new(1.0_f32, border));
        if *checked {
            let tick_col = if enabled { Color32::WHITE } else { Color32::from_rgb(140, 140, 140) };
            let p1 = Pos2::new(box_rect.min.x + 3.0, box_rect.center().y + 0.5);
            let p2 = Pos2::new(box_rect.min.x + 5.8, box_rect.max.y - 3.2);
            let p3 = Pos2::new(box_rect.max.x - 2.8, box_rect.min.y + 3.4);
            painter.line_segment([p1, p2], Stroke::new(1.8_f32, tick_col));
            painter.line_segment([p2, p3], Stroke::new(1.8_f32, tick_col));
        }

        let mut cur_x = box_rect.max.x + 5.0;
        if let Some(kind) = icon {
            let icon_rect = Rect::from_center_size(
                Pos2::new(cur_x + icon_sz * 0.5, rect.center().y),
                Vec2::splat(icon_sz),
            );
            paint_icon(painter, icon_rect, kind, enabled, false);
            cur_x += icon_sz + icon_gap;
        }
        painter.galley(
            Pos2::new(cur_x, rect.center().y - galley.size().y * 0.5),
            galley,
            text_col,
        );
    }

    (response, changed)
}

/// Crisp classic Windows white bordered single-line text input.
fn classic_line_edit(ui: &mut egui::Ui, value: &mut String, width: f32, tooltip: &str) -> bool {
    let enabled = ui.is_enabled();
    let mut changed = false;
    let fill = if enabled {
        Color32::WHITE
    } else {
        Color32::from_rgb(236, 236, 236)
    };
    let border = if enabled {
        Color32::from_rgb(140, 140, 140)
    } else {
        Color32::from_rgb(192, 192, 192)
    };
    egui::Frame::none()
        .fill(fill)
        .stroke(Stroke::new(1.0_f32, border))
        .rounding(Rounding::same(2.0))
        .inner_margin(egui::Margin::symmetric(5.0, 2.0))
        .show(ui, |ui| {
            let resp = ui
                .add(
                    egui::TextEdit::singleline(value)
                        .frame(false)
                        .desired_width((width - 12.0).max(44.0)),
                )
                .on_hover_text(tooltip);
            if resp.changed() {
                changed = true;
            }
        });
    changed
}

fn draw_file_row(
    ui: &mut egui::Ui,
    status: &str,
    path_str: &str,
    sharpen_count: usize,
    selected: bool,
    min_w: f32,
) -> Response {
    let text_col = if selected {
        Color32::WHITE
    } else {
        Color32::from_rgb(24, 24, 24)
    };
    let display = if sharpen_count > 0 {
        format!("{path_str} {}", "▲".repeat(sharpen_count))
    } else {
        path_str.to_string()
    };
    let galley = ui
        .painter()
        .layout_no_wrap(display, FontId::proportional(12.0), text_col);
    let has_badge = !status.is_empty();
    let badge_w = if has_badge { 18.0 } else { 0.0 };
    let row_w = (badge_w + galley.size().x + 8.0).max(min_w);
    let (rect, response) = ui.allocate_exact_size(Vec2::new(row_w, 20.0), Sense::click());

    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        if selected {
            painter.rect_filled(rect, Rounding::same(2.0), Color32::from_rgb(0, 120, 215));
        } else if response.hovered() {
            painter.rect_filled(rect, Rounding::same(2.0), Color32::from_rgb(232, 243, 253));
        }

        let mut x = rect.min.x + 3.0;
        if has_badge {
            let b_rect = Rect::from_center_size(Pos2::new(x + 6.5, rect.center().y), Vec2::splat(12.0));
            paint_status_badge(painter, b_rect, status);
            x += 17.0;
        }
        painter.galley(
            Pos2::new(x, rect.center().y - galley.size().y * 0.5),
            galley,
            text_col,
        );
    }
    response
}

fn paint_status_badge(painter: &Painter, rect: Rect, status: &str) {
    match status {
        "OK_SET" => {
            // Green box with white checkmark (✅)
            painter.rect_filled(rect, Rounding::same(2.5), Color32::from_rgb(46, 160, 67));
            let p1 = Pos2::new(rect.min.x + 2.5, rect.center().y + 0.5);
            let p2 = Pos2::new(rect.min.x + 5.0, rect.max.y - 2.8);
            let p3 = Pos2::new(rect.max.x - 2.3, rect.min.y + 3.0);
            painter.line_segment([p1, p2], Stroke::new(1.6_f32, Color32::WHITE));
            painter.line_segment([p2, p3], Stroke::new(1.6_f32, Color32::WHITE));
        }
        "OK_LAYER" => {
            // Bright green square (🟩)
            painter.rect_filled(rect.shrink(1.0), Rounding::same(2.0), Color32::from_rgb(56, 186, 86));
        }
        "OK_ANY" => {
            // Yellow square (🟨)
            painter.rect_filled(rect.shrink(1.0), Rounding::same(2.0), Color32::from_rgb(235, 185, 30));
        }
        "SKIP_ENLARGE" | "SKIP_BOUNDARY" => {
            // Orange circle with forward arrow (⏭)
            painter.circle_filled(rect.center(), 5.8, Color32::from_rgb(225, 138, 25));
            let pts = vec![
                Pos2::new(rect.min.x + 3.5, rect.min.y + 3.2),
                Pos2::new(rect.max.x - 3.2, rect.center().y),
                Pos2::new(rect.min.x + 3.5, rect.max.y - 3.2),
            ];
            painter.add(egui::Shape::convex_polygon(pts, Color32::WHITE, Stroke::NONE));
        }
        "FAIL_NOMAIN" => {
            // Red no-entry circle (⛔)
            painter.circle_filled(rect.center(), 5.8, Color32::from_rgb(212, 48, 42));
            painter.line_segment(
                [
                    Pos2::new(rect.min.x + 3.0, rect.center().y),
                    Pos2::new(rect.max.x - 3.0, rect.center().y),
                ],
                Stroke::new(2.0_f32, Color32::WHITE),
            );
        }
        _ => {
            // Red question circle (❓)
            painter.circle_filled(rect.center(), 5.8, Color32::from_rgb(196, 52, 42));
            painter.text(
                rect.center(),
                Align2::CENTER_CENTER,
                "?",
                FontId::proportional(9.5),
                Color32::WHITE,
            );
        }
    }
}

fn paint_icon(painter: &Painter, rect: Rect, kind: IconKind, enabled: bool, on_primary: bool) {
    let dim = |c: Color32| {
        if enabled {
            c
        } else {
            Color32::from_rgb(160, 160, 160)
        }
    };
    match kind {
        IconKind::Folder => {
            let tab = Rect::from_min_max(
                Pos2::new(rect.min.x + 0.5, rect.min.y + 1.5),
                Pos2::new(rect.min.x + 6.0, rect.min.y + 4.5),
            );
            let body = Rect::from_min_max(
                Pos2::new(rect.min.x + 0.5, rect.min.y + 3.5),
                Pos2::new(rect.max.x - 0.5, rect.max.y - 1.2),
            );
            painter.rect_filled(tab, Rounding::same(1.0), dim(Color32::from_rgb(225, 168, 32)));
            painter.rect(
                body,
                Rounding::same(1.5),
                dim(Color32::from_rgb(245, 198, 66)),
                Stroke::new(1.0_f32, dim(Color32::from_rgb(186, 134, 18))),
            );
        }
        IconKind::PsFile => {
            painter.rect(
                rect.shrink(0.5),
                Rounding::same(2.5),
                dim(Color32::from_rgb(0, 30, 54)),
                Stroke::new(1.0_f32, dim(Color32::from_rgb(49, 168, 255))),
            );
            painter.text(
                rect.center(),
                Align2::CENTER_CENTER,
                "Ps",
                FontId::proportional(8.5),
                dim(Color32::from_rgb(49, 168, 255)),
            );
        }
        IconKind::Plus => {
            let c = dim(Color32::from_rgb(34, 148, 68));
            painter.line_segment(
                [Pos2::new(rect.center().x, rect.min.y + 2.0), Pos2::new(rect.center().x, rect.max.y - 2.0)],
                Stroke::new(2.2_f32, c),
            );
            painter.line_segment(
                [Pos2::new(rect.min.x + 2.0, rect.center().y), Pos2::new(rect.max.x - 2.0, rect.center().y)],
                Stroke::new(2.2_f32, c),
            );
        }
        IconKind::ActionDoc => {
            let page = Rect::from_min_max(
                Pos2::new(rect.min.x + 1.5, rect.min.y + 0.8),
                Pos2::new(rect.max.x - 2.0, rect.max.y - 0.8),
            );
            painter.rect(
                page,
                Rounding::same(1.0),
                Color32::WHITE,
                Stroke::new(1.0_f32, dim(Color32::from_rgb(80, 120, 170))),
            );
            let line_col = dim(Color32::from_rgb(120, 150, 190));
            for dy in [3.5, 6.0, 8.5] {
                painter.line_segment(
                    [Pos2::new(page.min.x + 2.0, page.min.y + dy), Pos2::new(page.max.x - 2.0, page.min.y + dy)],
                    Stroke::new(1.0_f32, line_col),
                );
            }
            // Orange pencil tip accent
            painter.line_segment(
                [Pos2::new(rect.center().x + 1.0, rect.max.y - 2.0), Pos2::new(rect.max.x - 0.5, rect.min.y + 4.0)],
                Stroke::new(2.0_f32, dim(Color32::from_rgb(230, 130, 28))),
            );
        }
        IconKind::Book => {
            let cover = Rect::from_min_max(
                Pos2::new(rect.min.x + 1.5, rect.min.y + 1.0),
                Pos2::new(rect.max.x - 1.5, rect.max.y - 1.0),
            );
            painter.rect(
                cover,
                Rounding::same(1.5),
                dim(Color32::from_rgb(36, 124, 212)),
                Stroke::new(1.0_f32, dim(Color32::from_rgb(20, 86, 158))),
            );
            painter.line_segment(
                [Pos2::new(cover.min.x + 2.5, cover.min.y + 1.0), Pos2::new(cover.min.x + 2.5, cover.max.y - 1.0)],
                Stroke::new(1.0_f32, Color32::from_rgb(210, 232, 255)),
            );
        }
        IconKind::Gear => {
            let c = rect.center();
            let col = dim(Color32::from_rgb(85, 92, 102));
            for i in 0..8 {
                let angle = (i as f32) * std::f32::consts::FRAC_PI_4;
                let dir = Vec2::new(angle.cos(), angle.sin());
                painter.line_segment([c + dir * 3.5, c + dir * 5.8], Stroke::new(1.7_f32, col));
            }
            painter.circle_stroke(c, 3.6, Stroke::new(1.8_f32, col));
        }
        IconKind::Warning => {
            let top = Pos2::new(rect.center().x, rect.min.y + 1.0);
            let bl = Pos2::new(rect.min.x + 0.8, rect.max.y - 1.0);
            let br = Pos2::new(rect.max.x - 0.8, rect.max.y - 1.0);
            painter.add(egui::Shape::convex_polygon(
                vec![top, br, bl],
                dim(Color32::from_rgb(245, 192, 42)),
                Stroke::new(1.0_f32, dim(Color32::from_rgb(176, 122, 12))),
            ));
            painter.line_segment(
                [Pos2::new(rect.center().x, rect.min.y + 4.3), Pos2::new(rect.center().x, rect.max.y - 4.4)],
                Stroke::new(1.4_f32, Color32::from_rgb(40, 30, 10)),
            );
            painter.circle_filled(
                Pos2::new(rect.center().x, rect.max.y - 2.6),
                0.9,
                Color32::from_rgb(40, 30, 10),
            );
        }
        IconKind::Export => {
            let col = if on_primary && enabled {
                Color32::WHITE
            } else {
                dim(Color32::from_rgb(0, 112, 200))
            };
            let cx = rect.center().x;
            // Upward/outward arrow + tray
            painter.line_segment(
                [Pos2::new(cx, rect.min.y + 2.0), Pos2::new(cx, rect.max.y - 4.0)],
                Stroke::new(1.6_f32, col),
            );
            painter.line_segment(
                [Pos2::new(cx - 3.0, rect.min.y + 5.0), Pos2::new(cx, rect.min.y + 2.0)],
                Stroke::new(1.5_f32, col),
            );
            painter.line_segment(
                [Pos2::new(cx + 3.0, rect.min.y + 5.0), Pos2::new(cx, rect.min.y + 2.0)],
                Stroke::new(1.5_f32, col),
            );
            let y_bot = rect.max.y - 1.6;
            painter.line_segment(
                [Pos2::new(rect.min.x + 2.0, y_bot - 2.2), Pos2::new(rect.min.x + 2.0, y_bot)],
                Stroke::new(1.4_f32, col),
            );
            painter.line_segment(
                [Pos2::new(rect.min.x + 2.0, y_bot), Pos2::new(rect.max.x - 2.0, y_bot)],
                Stroke::new(1.4_f32, col),
            );
            painter.line_segment(
                [Pos2::new(rect.max.x - 2.0, y_bot - 2.2), Pos2::new(rect.max.x - 2.0, y_bot)],
                Stroke::new(1.4_f32, col),
            );
        }
    }
}

fn format_version_entry(
    item: &PhotoshopInstall,
    default_path: &str,
    running_paths: &BTreeSet<String>,
) -> String {
    let mut tags = Vec::new();
    if !default_path.is_empty() && item.path.eq_ignore_ascii_case(default_path) {
        tags.push("默认");
    }
    if running_paths.contains(&item.path.to_lowercase()) {
        tags.push("运行中");
    }
    if item.id.is_none() {
        tags.push("未注册 COM");
    }
    let prog = item
        .id
        .as_deref()
        .map(|id| format!(" ({id})"))
        .unwrap_or_default();
    let suffix = if tags.is_empty() {
        String::new()
    } else {
        format!(" [{}]", tags.join(" / "))
    };
    format!("{}{}{}", format_install_label(Some(item)), prog, suffix)
}

fn install_system_cjk_fonts(ctx: &Context) {
    let mut fonts = FontDefinitions::default();
    let candidates = [
        r"C:\Windows\Fonts\msyh.ttc",
        r"C:\Windows\Fonts\msyh.ttf",
        r"C:\Windows\Fonts\simhei.ttf",
        r"C:\Windows\Fonts\simsun.ttc",
    ];
    for path in candidates {
        if let Ok(bytes) = fs::read(path) {
            fonts
                .font_data
                .insert("system_cjk".to_owned(), FontData::from_owned(bytes));
            fonts
                .families
                .entry(FontFamily::Proportional)
                .or_default()
                .insert(0, "system_cjk".to_owned());
            fonts
                .families
                .entry(FontFamily::Monospace)
                .or_default()
                .push("system_cjk".to_owned());
            break;
        }
    }
    ctx.set_fonts(fonts);
}

fn configure_classic_windows_visuals(ctx: &Context) {
    let mut visuals = Visuals::light();
    visuals.window_fill = Color32::from_rgb(240, 240, 240);
    visuals.panel_fill = Color32::from_rgb(240, 240, 240);
    visuals.extreme_bg_color = Color32::WHITE;
    visuals.faint_bg_color = Color32::from_rgb(245, 245, 245);
    visuals.override_text_color = Some(Color32::from_rgb(24, 24, 24));

    visuals.widgets.noninteractive.bg_fill = Color32::from_rgb(240, 240, 240);
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, Color32::from_rgb(175, 175, 175));
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, Color32::from_rgb(36, 36, 36));
    visuals.widgets.noninteractive.rounding = Rounding::same(2.0);

    visuals.widgets.inactive.bg_fill = Color32::from_rgb(252, 252, 252);
    visuals.widgets.inactive.weak_bg_fill = Color32::from_rgb(248, 248, 248);
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, Color32::from_rgb(150, 150, 150));
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, Color32::from_rgb(24, 24, 24));
    visuals.widgets.inactive.rounding = Rounding::same(3.0);

    visuals.widgets.hovered.bg_fill = Color32::from_rgb(229, 241, 251);
    visuals.widgets.hovered.weak_bg_fill = Color32::from_rgb(229, 241, 251);
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, Color32::from_rgb(0, 120, 215));
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, Color32::from_rgb(16, 16, 16));
    visuals.widgets.hovered.rounding = Rounding::same(3.0);

    visuals.widgets.active.bg_fill = Color32::from_rgb(204, 228, 247);
    visuals.widgets.active.weak_bg_fill = Color32::from_rgb(204, 228, 247);
    visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, Color32::from_rgb(0, 84, 153));
    visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, Color32::BLACK);
    visuals.widgets.active.rounding = Rounding::same(3.0);

    visuals.selection.bg_fill = Color32::from_rgb(0, 120, 215);
    visuals.selection.stroke = Stroke::new(1.0_f32, Color32::WHITE);

    let mut style = (*ctx.style()).clone();
    style.visuals = visuals.clone();
    style.spacing.item_spacing = Vec2::new(6.0, 4.0);
    style.spacing.button_padding = Vec2::new(7.0, 2.0);
    style.text_styles.insert(TextStyle::Body, FontId::proportional(12.5));
    style.text_styles.insert(TextStyle::Button, FontId::proportional(12.5));
    style.text_styles.insert(TextStyle::Small, FontId::proportional(11.0));
    ctx.set_theme(egui::Theme::Light);
    ctx.set_style_of(egui::Theme::Light, style);
    ctx.set_visuals_of(egui::Theme::Light, visuals);
}

pub fn window_title() -> String {
    let base = concat!("151500PX-Export ", env!("CARGO_PKG_VERSION"));
    if is_current_process_elevated() {
        format!("{base} [UAC]")
    } else {
        base.to_string()
    }
}
