use super::{classic_button, classic_checkbox};
use crate::update::{self, Release, RunningApp};
use eframe::egui::{self, Color32, Context, Vec2};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::time::{Duration, Instant};

enum Event {
    Checked(Release),
    Progress(update::Progress),
    Downloaded(Vec<u8>),
    Failed(String),
}

pub(super) struct Updates {
    pub open: bool,
    pub restarting: bool,
    pub error: Option<String>,
    running: Result<RunningApp, String>,
    next: Instant,
    task: Option<Receiver<Event>>,
    release: Option<Release>,
    downloaded: Option<Vec<u8>>,
    progress: Option<update::Progress>,
    source: Option<&'static str>,
}

impl Updates {
    pub fn new() -> Self {
        Self {
            open: false,
            restarting: false,
            error: None,
            running: RunningApp::capture(),
            next: Instant::now() + Duration::from_secs(3),
            task: None,
            release: None,
            downloaded: None,
            progress: None,
            source: None,
        }
    }

    pub fn available(&self) -> bool {
        self.release.as_ref().is_some_and(Release::newer)
    }

    fn start(&mut self, ctx: &Context, download: Option<Release>) {
        if self.task.is_some() {
            return;
        }
        self.progress = None;
        self.source = None;
        self.error = None;
        let (tx, rx) = mpsc::channel();
        self.task = Some(rx);
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let result = match download {
                Some(release) => release
                    .download(|progress| {
                        let _ = tx.send(Event::Progress(progress));
                        ctx.request_repaint();
                    })
                    .map(Event::Downloaded),
                None => update::check().map(Event::Checked),
            };
            let _ = tx.send(result.unwrap_or_else(Event::Failed));
            ctx.request_repaint();
        });
    }

    pub fn tick(&mut self, ctx: &Context, auto: bool) {
        while let Some(rx) = &self.task {
            match rx.try_recv() {
                Ok(Event::Progress(progress)) => {
                    self.source = Some(progress.source);
                    self.progress = Some(progress);
                    continue;
                }
                Ok(Event::Checked(release)) => self.release = Some(release),
                Ok(Event::Downloaded(data)) => self.downloaded = Some(data),
                Ok(Event::Failed(error)) => self.error = Some(error),
                Err(TryRecvError::Empty) => return,
                Err(TryRecvError::Disconnected) => {
                    self.error = Some("更新任务中断，请重试。".into())
                }
            }
            self.progress = None;
            self.task = None;
            let minutes = if self.error.is_some() { 5 } else { 30 };
            self.next = Instant::now() + Duration::from_secs(minutes * 60);
        }
        if auto && self.downloaded.is_none() {
            if Instant::now() >= self.next {
                self.start(ctx, None);
            } else {
                ctx.request_repaint_after(self.next.saturating_duration_since(Instant::now()));
            }
        }
    }

    pub fn show(&mut self, ctx: &Context, auto: &mut bool, exporting: bool, queued: usize) -> bool {
        if !self.open {
            return false;
        }
        let mut open = true;
        let mut install = false;
        egui::Window::new("应用更新")
            .open(&mut open)
            .default_width(315.0)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                ui.set_max_width(315.0);
                ui.horizontal(|ui| {
                    ui.strong(format!("当前版本 v{}", update::CURRENT));
                    ui.hyperlink_to("GitHub 正式版", update::LATEST);
                });
                classic_checkbox(ui, auto, "自动检查更新", None);
                ui.small("启动后和每 30 分钟检查一次，下载和安装需手动确认。");
                ui.separator();
                if let (Some(progress), Some(release)) = (self.progress, &self.release) {
                    let total = release.size;
                    ui.label(format!("下载线路　{}", progress.source));
                    ui.add(
                        egui::ProgressBar::new(progress.bytes as f32 / total as f32)
                            .show_percentage(),
                    );
                } else if self.task.is_some() {
                    ui.label("正在检查 GitHub 正式版…");
                } else if let (Some(_), Some(release)) = (&self.downloaded, &self.release) {
                    ui.label(format!("v{} 已通过 SHA-256 校验。", release.version));
                    if let Some(source) = self.source {
                        ui.small(format!("下载线路　{source}"));
                    }
                    ui.label("安装将保留旧版备份，只重启导出工具。");
                    if exporting {
                        ui.label("导出结束后才能安装。");
                    } else if queued > 0 {
                        ui.label(format!("重启将清空列表中的 {queued} 项，磁盘文件会保留。"));
                    }
                    ui.horizontal(|ui| {
                        ui.add_enabled_ui(!exporting, |ui| {
                            install = classic_button(
                                ui,
                                "安装并重启",
                                Vec2::new(112.0, 25.0),
                                None,
                                true,
                            )
                            .clicked();
                        });
                        if classic_button(ui, "重新检查", Vec2::new(88.0, 25.0), None, false)
                            .clicked()
                        {
                            self.downloaded = None;
                            self.start(ctx, None);
                        }
                    });
                } else {
                    if let Some(r) = &self.release {
                        if r.newer() {
                            ui.label(format!(
                                "可更新至 v{}（{:.1} MB）",
                                r.version,
                                r.size as f64 / 1e6
                            ));
                            ui.small("优先使用镜像加速，失败时自动切换到 GitHub。");
                        } else if self.error.is_none() {
                            ui.label("已是最新版本。");
                        }
                    }
                    ui.horizontal(|ui| {
                        if self.available()
                            && classic_button(ui, "下载并校验", Vec2::new(108.0, 25.0), None, true)
                                .clicked()
                        {
                            self.start(ctx, self.release.clone());
                        }
                        if classic_button(
                            ui,
                            "检查更新",
                            Vec2::new(88.0, 25.0),
                            None,
                            !self.available(),
                        )
                        .clicked()
                        {
                            self.start(ctx, None);
                        }
                    });
                }
                if let Some(error) = &self.error {
                    ui.colored_label(Color32::from_rgb(180, 45, 36), error);
                }
            });
        self.open = open;
        install && !exporting
    }

    pub fn install(&mut self) -> Result<(), String> {
        let release = self.release.as_ref().ok_or("请先检查更新。")?;
        let bytes = self.downloaded.as_ref().ok_or("请先下载新版。")?;
        self.running
            .as_ref()
            .map_err(Clone::clone)?
            .install(release, bytes)?;
        self.restarting = true;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Event as Input, PointerButton, Pos2, RawInput, Rect, Shape};

    #[test]
    fn installation_requires_an_idle_exporter_and_a_click() {
        let ctx = Context::default();
        let mut updates = Updates::new();
        updates.open = true;
        updates.release = Some(
            serde_json::from_value(serde_json::json!({
                "version": "99.0.0", "size": 2, "sha256": "0".repeat(64)
            }))
            .unwrap(),
        );
        updates.downloaded = Some(b"MZ".to_vec());
        updates.next = Instant::now();
        updates.tick(&ctx, true);
        assert!(
            updates.task.is_none(),
            "automatic check replaced a pending download"
        );
        let mut time = 0.0;
        let mut frame = |busy, events| {
            time += 0.2;
            let mut install = false;
            let mut auto = true;
            let input = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(355.0, 440.0))),
                time: Some(time),
                events,
                ..Default::default()
            };
            let out = ctx.run(input, |ctx| install = updates.show(ctx, &mut auto, busy, 1));
            let button = out.shapes.into_iter().find_map(|item| match item.shape {
                Shape::Text(t) if t.galley.text() == "安装并重启" => {
                    Some(t.pos + t.galley.size() * 0.5)
                }
                _ => None,
            });
            (install, button)
        };
        for busy in [true, false] {
            assert!(!frame(busy, vec![]).0);
            let pos = frame(busy, vec![]).1.unwrap();
            assert!(!frame(busy, vec![Input::PointerMoved(pos)]).0);
            for pressed in [true, false] {
                let click = Input::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Default::default(),
                };
                assert_eq!(frame(busy, vec![click]).0, !busy && !pressed);
            }
        }
    }
}
