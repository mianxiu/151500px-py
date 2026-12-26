//! Recovery is separate from the option that actively quits a running PS.
use super::*;

const LIMIT: usize = 3;
const EXIT_WAIT_MS: u32 = 20_000;

pub(super) enum Ready {
    Method(i32),
    Exited(u32),
}

pub(super) fn confirm_exit(app: &ComApp, cause: &str) -> Result<u32, String> {
    app.exited_pid(EXIT_WAIT_MS)?.ok_or_else(|| {
        format!("PS 连接异常，20 秒内未确认原进程退出。未重复启动或重发文件。{cause}")
    })
}

pub(super) fn prepare(app: &ComApp) -> Result<Ready, String> {
    if let Some(pid) = app.exited_pid(0)? {
        return Ok(Ready::Exited(pid));
    }
    match app.javascript_method() {
        Ok(method) => Ok(Ready::Method(method)),
        Err(err) => confirm_exit(app, &err).map(Ready::Exited),
    }
}

pub(super) struct Recovery {
    disabled: Option<&'static str>,
    attempts: usize,
}

impl Recovery {
    pub(super) fn new(s: &ExportSettings, initial_docs: Option<i32>) -> Self {
        let disabled = if !s.resume_after_ps_exit {
            Some("已关闭退出后续导")
        } else if !s.close_document {
            Some("未开启自动关闭导出文档")
        } else if initial_docs != Some(0) {
            Some("批次开始时有打开的文档或无法确认文档数")
        } else {
            None
        };
        Self {
            disabled,
            attempts: 0,
        }
    }

    pub(super) fn status(&self) -> &str {
        self.disabled.unwrap_or("开启")
    }

    fn reserve(&mut self, others: &[u32]) -> Result<(), String> {
        if let Some(reason) = self.disabled {
            return Err(format!("Photoshop 已退出，未续导。{reason}"));
        }
        if self.attempts >= LIMIT {
            return Err(format!(
                "本批已恢复 {LIMIT} 次，PS 再次退出，停止自动启动。"
            ));
        }
        if !others.is_empty() {
            return Err(format!(
                "检测到其他 Photoshop 会话 {others:?}，为保护现有文档已停止续导。"
            ));
        }
        self.attempts += 1;
        Ok(())
    }

    pub(super) fn resume(
        &mut self,
        target: &ResolvedTarget,
        pid: u32,
        next: usize,
        log: &mut BatchLog,
        on_event: &mut impl FnMut(BatchEvent),
    ) -> Result<ComApp, String> {
        log.issue(format!(
            "【PS 已退出】原 PID={pid} | 下一个未开始文件={next}"
        ));
        self.reserve(&photoshop_process_ids())?;
        let reason = format!(
            "原 PS 已退出，正在通过桌面助手启动 {}，从第 {next} 份续导（{}/{LIMIT}）",
            target.name, self.attempts
        );
        log.stage(&reason);
        on_event(BatchEvent::RestartingPs { reason });
        let fresh = ComApp::connect_or_launch(&ResolvedTarget {
            running_pid: None,
            ..target.clone()
        })
        .map_err(|e| format!("启动原版本 Photoshop 续导失败：{e}"))?;
        verify_version(&fresh, target)?;
        if current_open_doc_count(&fresh) != Some(0) {
            return Err("重启后有打开的文档或恢复状态未确认，已停止续导，未关闭任何文档。".into());
        }
        log.restarted();
        log.line(format!(
            "【续导成功】从第 {next} 份开始 | {}",
            log::ps_status()
        ));
        Ok(fresh)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "read-only check of an explicitly selected running Photoshop"]
    fn live_check_running_process() {
        let pid: u32 = std::env::var("STRESS_PS_PID").unwrap().parse().unwrap();
        let target = preflight_photoshop(&PhotoshopComDefault::default()).unwrap();
        assert_eq!(target.running_pid, Some(pid));
        let app = ComApp::connect_or_launch(&target).unwrap();
        assert_eq!(app.exited_pid(0).unwrap(), None);
        assert!(matches!(prepare(&app), Ok(Ready::Method(_))));
        let docs = current_open_doc_count(&app).unwrap();
        let mut recovery = Recovery::new(&ExportSettings::default(), Some(docs));
        if docs > 0 {
            assert!(recovery.reserve(&[]).is_err());
        }
        assert_eq!(photoshop_process_ids(), [pid]);
        assert_eq!(current_open_doc_count(&app), Some(docs));
        println!("PS {pid}, {docs} docs, recovery: {}", recovery.status());
    }

    #[test]
    fn passive_recovery_is_independent_and_bounded() {
        let s = ExportSettings::default();
        assert!(!s.allow_ps_restart);
        let mut recovery = Recovery::new(&s, Some(0));
        assert!(recovery.reserve(&[77]).is_err());
        for _ in 0..3 {
            recovery.reserve(&[]).unwrap();
        }
        assert!(recovery.reserve(&[]).is_err());
    }

    #[test]
    fn recovery_respects_documents_and_opt_out() {
        let mut s = ExportSettings::default();
        for n in [None, Some(1)] {
            assert!(Recovery::new(&s, n).reserve(&[]).is_err());
        }
        s.close_document = false;
        assert!(Recovery::new(&s, Some(0)).reserve(&[]).is_err());
        s.close_document = true;
        s.allow_ps_restart = true;
        s.resume_after_ps_exit = false;
        assert!(Recovery::new(&s, Some(0)).reserve(&[]).is_err());
    }
}
