//! Photoshop can block a synchronous save on the nested-groups warning
//! even with DialogModes.NO. Only accept that notice on our own copy.
use super::{valid_id, ProcessWatch, SafeComApp};
use std::io::Write;
use std::sync::mpsc;
use std::time::Duration;
use windows::core::w;
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{
    FindWindowExW, GetClassNameW, GetDlgItem, GetWindow, GetWindowTextW, GetWindowThreadProcessId,
    IsWindowVisible, SendMessageTimeoutW, GW_OWNER, SMTO_ABORTIFHUNG, WM_COMMAND, WM_GETTEXT,
};

fn nested_groups_notice(text: &str, button: &str) -> bool {
    matches!(
        (text.trim(), button.trim()),
        ("此文档包含嵌套的图层组，如果在版本低于 Photoshop CS6 的应用程序中打开，外观可能会发生变化。", "确定")
            | ("This document contains nested layer groups that may change in appearance if opened in applications older than Photoshop CS6.", "OK")
    )
}

fn matches_window(hwnd: HWND, pid: u32, class: &str) -> bool {
    let mut owner = 0;
    let mut name = [0u16; 64];
    unsafe {
        GetWindowThreadProcessId(hwnd, Some(&mut owner));
        owner == pid && IsWindowVisible(hwnd).as_bool() && {
            let n = GetClassNameW(hwnd, &mut name) as usize;
            String::from_utf16_lossy(&name[..n]) == class
        }
    }
}

fn control_text(hwnd: HWND) -> String {
    let mut buf = [0u16; 512];
    let mut n = 0;
    // GetWindowTextW cannot read the text of another process's child controls.
    let ok = unsafe {
        SendMessageTimeoutW(
            hwnd,
            WM_GETTEXT,
            WPARAM(buf.len()),
            LPARAM(buf.as_mut_ptr() as isize),
            SMTO_ABORTIFHUNG,
            200,
            Some(&mut n),
        )
    };
    if ok.0 == 0 || n >= buf.len() - 1 {
        return String::new();
    }
    String::from_utf16_lossy(&buf[..n])
}

fn matching_button(dialog: HWND, pid: u32, marker: &str) -> Option<HWND> {
    unsafe {
        if !matches_window(dialog, pid, "PSDialogBox") {
            return None;
        }
        let owner = GetWindow(dialog, GW_OWNER).ok()?;
        let text = GetDlgItem(dialog, 201).ok()?;
        let button = GetDlgItem(dialog, 10).ok()?;
        if !matches_window(owner, pid, "Photoshop")
            || !matches_window(text, pid, "Static")
            || !matches_window(button, pid, "Button")
            || !nested_groups_notice(&control_text(text), &control_text(button))
        {
            return None;
        }
        let mut title = [0u16; 512];
        let n = GetWindowTextW(owner, &mut title) as usize;
        String::from_utf16_lossy(&title[..n])
            .starts_with(marker)
            .then_some(button)
    }
}

fn watch_save(process: &ProcessWatch, marker: &str, stop: mpsc::Receiver<()>) {
    let mut handled = Vec::new();
    while stop.recv_timeout(Duration::from_millis(200)) == Err(mpsc::RecvTimeoutError::Timeout) {
        if !matches!(process.exited_pid(0), Ok(None)) {
            return;
        }
        let mut after = HWND::default();
        while let Ok(dialog) =
            unsafe { FindWindowExW(None, after, w!("PSDialogBox"), w!("Adobe Photoshop")) }
        {
            after = dialog;
            if handled.contains(&dialog) {
                continue;
            }
            let Some(button) = matching_button(dialog, process.pid, marker) else {
                continue;
            };
            if stop.try_recv() != Err(mpsc::TryRecvError::Empty)
                || !matches!(process.exited_pid(0), Ok(None))
                || !matches_window(dialog, process.pid, "PSDialogBox")
                || unsafe { GetDlgItem(dialog, 10) }.ok() != Some(button)
            {
                return;
            }
            // One command per window, including on timeout. Never toggle
            // "Don't show again" or send input to the foreground window.
            handled.push(dialog);
            unsafe {
                let _ = SendMessageTimeoutW(
                    dialog,
                    WM_COMMAND,
                    WPARAM(10),
                    LPARAM(button.0 as isize),
                    SMTO_ABORTIFHUNG,
                    1000,
                    None,
                );
            }
            let _ = writeln!(
                std::io::stderr(),
                "已向本次导出副本的 CS6 嵌套图层组提示发送确认。"
            );
        }
    }
}

impl SafeComApp {
    pub fn invoke_export(
        &self,
        method: i32,
        script: &str,
        request_id: &str,
    ) -> Result<String, String> {
        let process = self
            .process
            .as_ref()
            .ok_or("无法确认本次导出的 Photoshop 进程")?;
        if !valid_id(request_id) || process.exited_pid(0)?.is_some() {
            return Err("导出请求或目标 Photoshop 进程已失效".into());
        }
        let marker = format!("__1500px_export_{request_id}__");
        std::thread::scope(|scope| {
            let (stop, receiver) = mpsc::channel();
            std::thread::Builder::new()
                .name("ps-save-notice".into())
                .spawn_scoped(scope, || watch_save(process, &marker, receiver))
                .map_err(|e| format!("无法启动兼容提示检查：{e}"))?;
            let result = self.invoke_javascript(method, script);
            drop(stop);
            result
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_accept_the_exact_cs6_notice_and_confirmation() {
        let warning = "此文档包含嵌套的图层组，如果在版本低于 Photoshop CS6 的应用程序中打开，外观可能会发生变化。";
        assert!(nested_groups_notice(warning, "确定"));
        assert!(!nested_groups_notice(warning, "不再显示"));
        assert!(!nested_groups_notice("是否保存对原稿的更改？", "确定"));
        assert!(!nested_groups_notice("Photoshop CS6", "确定"));
        assert!(!nested_groups_notice(
            &format!("{warning} 继续覆盖？"),
            "确定"
        ));
    }
}
