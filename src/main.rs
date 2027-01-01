#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod bounds;
mod exporter;
mod files;
mod photoshop_com;
mod resize;
mod settings;
mod ui;
mod update;
mod uxp_install;

use eframe::egui;
use photoshop_com::{test_connection, PhotoshopComDefault, SingleInstanceGuard};

const APP_ICON_ICO: &[u8] = include_bytes!("../Assets/icon.ico");

#[cfg(windows)]
fn attach_parent_console_if_needed() {
    extern "system" {
        fn AttachConsole(dwProcessId: u32) -> i32;
    }
    unsafe {
        let _ = AttachConsole(u32::MAX); // ATTACH_PARENT_PROCESS
    }
}

fn load_window_icon() -> Option<egui::IconData> {
    let img = image::load_from_memory(APP_ICON_ICO).ok()?;
    let rgba = img.to_rgba8();
    let (width, height) = rgba.dimensions();
    Some(egui::IconData {
        rgba: rgba.into_raw(),
        width,
        height,
    })
}

fn main() {
    let args: Vec<String> = std::env::args().collect();

    if args.get(1).map(String::as_str) == Some("--check-update") {
        #[cfg(windows)]
        attach_parent_console_if_needed();
        match update::check() {
            Ok(release) => println!(
                "current={} latest={} available={}",
                update::CURRENT, release.version, release.newer()
            ),
            Err(e) => {
                eprintln!("{e}");
                std::process::exit(1);
            }
        }
        return;
    }

    if args.get(1).map(String::as_str) == Some("--ps-launch-worker") {
        if args.len() != 3 || photoshop_com::launch_worker(&args[2]).is_err() {
            std::process::exit(1);
        }
        return;
    }

    if args.get(1).map(String::as_str) == Some("--start-photoshop") {
        #[cfg(windows)]
        attach_parent_console_if_needed();
        let result = exporter::preflight_photoshop(&PhotoshopComDefault::default())
            .and_then(|target| photoshop_com::ComApp::connect_or_launch(&target))
            .and_then(|app| app.version());
        match result {
            Ok(version) => println!("Photoshop {version} 已就绪"),
            Err(e) => {
                eprintln!("启动失败：{e}");
                std::process::exit(1);
            }
        }
        return;
    }

    if args.iter().any(|a| a == "--com-status") {
        #[cfg(windows)]
        attach_parent_console_if_needed();
        let manager = PhotoshopComDefault::default();
        match manager.status() {
            Ok(st) => {
                let report = test_connection(&manager, true);
                let out = serde_json::json!({
                    "status": st,
                    "diagnostic": {
                        "ok": report.ok,
                        "connected": report.connected,
                        "message": report.message,
                    }
                });
                println!("{}", serde_json::to_string_pretty(&out).unwrap());
                std::process::exit(0);
            }
            Err(err) => {
                eprintln!("ERROR: {err}");
                std::process::exit(1);
            }
        }
    }

    if args.iter().any(|a| a == "--uxp-status") {
        #[cfg(windows)]
        attach_parent_console_if_needed();
        let st = uxp_install::UxpInstaller::default().status();
        println!(
            "installed={} matches_builtin={} version={} index={} dir={}",
            st.installed,
            st.matches_builtin,
            st.installed_version,
            st.index_state,
            st.plugin_dir.display()
        );
        std::process::exit(0);
    }

    if args.iter().any(|a| a == "--smoke-test") {
        #[cfg(windows)]
        attach_parent_console_if_needed();
        match exporter::run_live_smoke_test() {
            Ok(msg) => {
                println!("{msg}");
                std::process::exit(0);
            }
            Err(err) => {
                eprintln!("SMOKE TEST FAILED: {err}");
                std::process::exit(1);
            }
        }
    }

    // A replacement may start while the old window is finishing its normal shutdown.
    let updating = args.get(1).map(String::as_str) == Some("--after-update");
    let start = std::time::Instant::now();
    let _instance_guard = loop {
        let guard = SingleInstanceGuard::acquire("Local\\151500px-export-single-instance");
        if !guard.already_running {
            break guard;
        }
        if !updating || start.elapsed().as_secs() >= 15 {
            return;
        }
        drop(guard);
        std::thread::sleep(std::time::Duration::from_millis(100));
    };

    let mut viewport = egui::ViewportBuilder::default()
        .with_inner_size([390.0, 520.0])
        .with_min_inner_size([355.0, 440.0])
        .with_drag_and_drop(true);
    if let Some(icon) = load_window_icon() {
        viewport = viewport.with_icon(icon);
    }

    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    let _ = eframe::run_native(
        &ui::window_title(),
        options,
        Box::new(|cc| Ok(Box::new(ui::ExportApp::new(cc)))),
    );
}
