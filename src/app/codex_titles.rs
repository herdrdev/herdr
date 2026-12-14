//! Opt-in client-side attribution for a shared Codex daemon. Only the TUI
//! writes the terminal title to the PTY of the pane displaying a thread.
mod lookup;

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::time::{Duration, Instant};

use tokio::sync::oneshot;

use super::App;
use crate::agent_resume::AgentSessionRef;
use crate::detect::Agent;
use crate::layout::PaneId;

type Matches = HashMap<String, String>;

fn codex_prefix(title: &str) -> Option<&str> {
    lookup::prefix(crate::platform::terminal_title_for_presentation(title).trim())
}

pub(super) struct CodexTitles {
    root: PathBuf,
    pending: HashSet<PaneId>,
    pub(super) deadline: Option<Instant>,
    scan: Option<oneshot::Receiver<Matches>>,
    retry: Duration,
}

impl CodexTitles {
    pub(super) fn from_env() -> Option<Self> {
        if std::env::var("HERDR_CODEX_TITLE_BINDING").as_deref() != Ok("1") {
            return None;
        }
        let root = crate::integration::codex_dir().ok()?.join("sessions");
        Some(Self::new(root))
    }

    fn new(root: PathBuf) -> Self {
        Self {
            root,
            pending: HashSet::new(),
            deadline: None,
            scan: None,
            retry: Duration::from_secs(1),
        }
    }

    pub(super) fn observe(&mut self, pane: PaneId, title: Option<&str>) {
        if title.and_then(codex_prefix).is_some() {
            self.pending.insert(pane);
            self.retry = Duration::from_secs(1);
            self.deadline = Some(Instant::now() + Duration::from_millis(100));
        } else {
            self.pending.remove(&pane);
        }
    }

    fn poll(&mut self, now: Instant, app: &mut App) {
        self.deadline = None;
        let mut matches = None;
        if let Some(scan) = self.scan.as_mut() {
            match scan.try_recv() {
                Err(oneshot::error::TryRecvError::Empty) => {
                    self.deadline = Some(now + Duration::from_millis(100));
                    return;
                }
                Ok(result) => matches = Some(result),
                Err(oneshot::error::TryRecvError::Closed) => matches = Some(Matches::new()),
            }
            self.scan = None;
        }

        let mut prefixes = Vec::new();
        // Re-read the live PTY after the asynchronous lookup. A different
        // thread may already have replaced this one via /new or /resume.
        self.pending.retain(|&pane| {
            let Some((ws_idx, view)) = app.find_pane(pane) else {
                return false;
            };
            let terminal_id = view.attached_terminal_id.clone();
            let Some(runtime) = app.terminal_runtimes.get(&terminal_id) else {
                return false;
            };
            let Some(title) = runtime.terminal_title() else {
                return false;
            };
            let Some(prefix) = codex_prefix(&title) else {
                return false;
            };
            let Some(terminal) = app.state.terminals.get_mut(&terminal_id) else {
                return false;
            };
            // OSC program status supersedes the process detector. During
            // startup we can receive the title before either one is ready.
            match terminal.effective_known_agent() {
                Some(Agent::Codex) => {}
                None => return true,
                Some(_) => return false,
            }
            let Some(found) = &matches else {
                prefixes.push(prefix.to_owned());
                return true;
            };
            let Some(id) = found.get(prefix) else {
                return true;
            };
            let Some(session_ref) = AgentSessionRef::id(id.clone()) else {
                return false;
            };
            if terminal.bind_codex_title(session_ref) {
                app.state.mark_session_dirty();
                app.schedule_session_save();
                app.emit_pane_updated(ws_idx, pane);
            }
            false
        });

        if !prefixes.is_empty() {
            // One metadata-only scan per batch, never on the UI thread.
            let (tx, rx) = oneshot::channel();
            let root = self.root.clone();
            self.scan = Some(rx);
            tokio::task::spawn_blocking(move || {
                let result = lookup::resolve(&root, &prefixes).unwrap_or_else(|err| {
                    tracing::debug!(%err, "could not resolve Codex session filenames");
                    Matches::new()
                });
                let _ = tx.send(result);
            });
            self.deadline = Some(now + Duration::from_millis(100));
        } else if !self.pending.is_empty() {
            // Rollout creation can be delayed until the first user message.
            self.deadline = Some(now + self.retry);
            self.retry = (self.retry * 2).min(Duration::from_secs(5));
        }
    }
}

impl App {
    pub(crate) fn poll_codex_titles(&mut self, now: Instant) {
        if self
            .codex_titles
            .as_ref()
            .and_then(|titles| titles.deadline)
            .is_none_or(|at| now < at)
        {
            return;
        }
        let mut titles = self.codex_titles.take().unwrap();
        titles.poll(now, self);
        self.codex_titles = Some(titles);
    }
}

#[cfg(test)]
mod tests {
    use crate::app::{App, AppPolicy};
    use crate::config::Config;
    use crate::detect::Agent;
    use crate::workspace::Workspace;

    const A: &str = "019a0000-0000-7000-8000-000000000001";
    const B: &str = "019b0000-0000-7000-8000-000000000002";

    fn fixture() -> App {
        let mut app = App::new(
            &Config::default(),
            AppPolicy::TEST,
            None,
            tokio::sync::mpsc::unbounded_channel().1,
            crate::api::EventHub::default(),
        );
        app.state.workspaces = vec![Workspace::test_new("first"), Workspace::test_new("second")];
        app.state.active = Some(0);
        app.state.ensure_test_terminals();
        for terminal in app.state.terminals.values_mut() {
            terminal.detected_agent = Some(Agent::Codex);
        }
        app
    }

    fn report(app: &mut App, id: &str, seq: u64) {
        let pane = app.state.workspaces[0].tabs[0].root_pane;
        let request = serde_json::from_value(serde_json::json!({
            "id":"hook", "method":"pane.report_agent_session",
            "params":{"pane_id":app.pane_info(0,pane).unwrap().pane_id,
                      "agent":"codex", "source":"herdr:codex", "agent_session_id":id,
                      "session_start_source":"resume", "seq":seq}
        }))
        .unwrap();
        let _ = app.handle_api_request(request);
    }

    #[tokio::test]
    async fn wrong_pane_hook_cannot_overwrite_verified_session() {
        let mut app = fixture();
        report(&mut app, A, 1);
        let pane = app.state.workspaces[0].tabs[0].root_pane;
        let id = app.state.workspaces[0].terminal_id(pane).unwrap().clone();
        assert_eq!(
            app.state.terminals[&id]
                .persisted_agent_session
                .as_ref()
                .unwrap()
                .session_ref
                .value,
            A
        );
        app.codex_titles = Some(super::CodexTitles::new("unused".into()));
        report(&mut app, B, 2);
        assert_eq!(
            app.state.terminals[&id]
                .persisted_agent_session
                .as_ref()
                .unwrap()
                .session_ref
                .value,
            A
        );
    }

    fn display(app: &mut App, index: usize, thread: &str) {
        let ws = &app.state.workspaces[index];
        let pane = ws.tabs[0].root_pane;
        let terminal = ws.terminal_id(pane).unwrap().clone();
        if app.terminal_runtimes.get(&terminal).is_none() {
            let runtime = crate::terminal::TerminalRuntime::test_with_screen_bytes(80, 24, b"");
            app.terminal_runtimes.insert(terminal.clone(), runtime);
        }
        let runtime = app.terminal_runtimes.get(&terminal).unwrap();
        let osc = format!("\x1b]0;codex | {}...\x07", &thread[..29]);
        runtime.test_process_pty_bytes(osc.as_bytes());
        app.sync_terminal_titles(&std::collections::HashSet::from([pane]));
    }

    fn resolve_scan(app: &mut App, ids: &[&str]) {
        let (tx, rx) = tokio::sync::oneshot::channel();
        let titles = app.codex_titles.as_mut().unwrap();
        titles.scan = Some(rx);
        tx.send(
            ids.iter()
                .map(|id| (id[..29].to_owned(), id.to_string()))
                .collect(),
        )
        .unwrap();
        let deadline = titles.deadline.unwrap();
        app.poll_codex_titles(deadline);
    }

    #[tokio::test]
    async fn two_panes_switch_threads_and_restore_independently() {
        let mut app = fixture();
        app.codex_titles = Some(super::CodexTitles::new("unused".into()));
        display(&mut app, 0, A);
        display(&mut app, 1, B);
        resolve_scan(&mut app, &[A, B]);
        report(&mut app, B, 2);
        let second_pane = app.state.workspaces[1].tabs[0].root_pane;
        let second_id = app.state.workspaces[1]
            .terminal_id(second_pane)
            .unwrap()
            .clone();
        let second = app.state.terminals.get_mut(&second_id).unwrap();
        second.restore_reported_resume(crate::agent_resume::ReportedAgentResume {
            source: "herdr:codex".into(),
            agent: "codex".into(),
            argv: vec!["codex".into(), "resume".into(), B.into()],
        });
        // A real TUI starts reporting its own program status after startup.
        second.set_program_status_at(
            Some(crate::detect::ProgramStatus {
                agent: Some(Agent::Codex),
                state: crate::detect::AgentState::Idle,
            }),
            std::time::Instant::now(),
        );
        assert_eq!(second.detected_agent, None);
        let third = "019c0000-0000-7000-8000-000000000003";
        display(&mut app, 1, third);
        resolve_scan(&mut app, &[B]);
        assert_eq!(
            app.state.terminals[&second_id]
                .persisted_agent_session
                .as_ref()
                .unwrap()
                .session_ref
                .value,
            B
        );
        resolve_scan(&mut app, &[third]);
        assert!(app.state.terminals[&second_id].reported_resume().is_none());
        let snapshot = crate::persist::capture(
            &app.state.workspaces,
            &app.state.terminals,
            &app.terminal_runtimes,
            app.state.active,
            app.state.selected,
        );
        let bytes = serde_json::to_vec(&snapshot).unwrap();
        let saved = serde_json::from_slice(&bytes).unwrap();
        let (workspaces, terminals, _) = crate::persist::restore(
            &saved,
            None,
            24,
            80,
            1000,
            "",
            Default::default(),
            true,
            app.event_tx.clone(),
            app.render_notify.clone(),
            app.render_dirty.clone(),
        );
        assert_eq!(workspaces.len(), 2);
        for (ws, id) in workspaces.iter().zip([A, third]) {
            let key = ws.terminal_id(ws.tabs[0].root_pane).unwrap();
            let plan = terminals[key].pending_agent_resume_plan.as_ref().unwrap();
            assert_eq!(plan.argv, ["codex", "resume", id]);
        }
    }
}
