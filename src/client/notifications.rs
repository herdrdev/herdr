use std::io;

use tracing::{debug, warn};

use crate::protocol::NotifyKind;

use super::{events::ClientLoopEvent, shell};

#[cfg(not(windows))]
use crate::platform::show_desktop_notification as show_untargeted_system_notification;

#[cfg(windows)]
fn queue_system_notification(
    task: impl FnOnce() -> io::Result<bool> + Send + 'static,
) -> io::Result<bool> {
    type Task = Box<dyn FnOnce() -> io::Result<bool> + Send>;
    static QUEUE: std::sync::OnceLock<tokio::sync::mpsc::UnboundedSender<Task>> =
        std::sync::OnceLock::new();
    let queue = QUEUE.get_or_init(|| {
        let (sender, mut receiver) = tokio::sync::mpsc::unbounded_channel::<Task>();
        // Preserve replacement order while keeping native waits off the client loop.
        tokio::spawn(async move {
            while let Some(task) = receiver.recv().await {
                let result = tokio::task::spawn_blocking(task)
                    .await
                    .unwrap_or_else(|err| Err(io::Error::other(err)));
                if let Err(err) = result {
                    warn!(err = %err, "failed to emit system notification");
                }
            }
        });
        sender
    });
    queue.send(Box::new(task)).map_err(|_| {
        io::Error::new(
            io::ErrorKind::BrokenPipe,
            "notification delivery queue closed",
        )
    })?;
    Ok(true)
}

#[cfg(windows)]
fn show_untargeted_system_notification(title: &str, body: Option<&str>) -> io::Result<bool> {
    let title = title.to_owned();
    let body = body.map(str::to_owned);
    queue_system_notification(move || {
        crate::platform::show_desktop_notification(&title, body.as_deref())
    })
}

// Return an error only before launch, when native fallback cannot duplicate a popup.
async fn run_notification_command(
    command: &mut tokio::process::Command,
    payload: &[u8],
) -> io::Result<bool> {
    use std::process::Stdio;
    use tokio::io::AsyncWriteExt;

    static SLOTS: tokio::sync::Semaphore = tokio::sync::Semaphore::const_new(32);
    let _slot = SLOTS.try_acquire().map_err(io::Error::other)?;
    let mut child = command
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .kill_on_drop(true)
        .spawn()?;
    // A notifier can close stdin early and still report a click. Always reap it.
    if let Some(mut stdin) = child.stdin.take() {
        if let Err(err) = stdin.write_all(payload).await {
            if err.kind() != io::ErrorKind::BrokenPipe {
                warn!(%err, "could not write notification");
            }
        }
    }
    match child.wait().await {
        Ok(status) if status.code() == Some(10) => return Ok(true),
        Ok(status) if status.success() => {}
        result => warn!(?command, ?result, "notification command failed"),
    }
    Ok(false)
}

pub(super) fn handle_shell_notification_effects(
    effects: Vec<shell::ClientShellNotificationEffect>,
    sound_config: &crate::config::SoundConfig,
    event_tx: &tokio::sync::mpsc::Sender<ClientLoopEvent>,
) {
    for effect in effects {
        match effect {
            shell::ClientShellNotificationEffect::Sound { sound, agent } => {
                let agent = agent.as_deref().and_then(crate::detect::parse_agent_label);
                if sound_config.allows(agent) {
                    crate::sound::play(sound, sound_config);
                }
            }
            shell::ClientShellNotificationEffect::Terminal { title, body } => {
                if let Err(err) = crate::terminal_notify::show_notification(&title, body.as_deref())
                {
                    warn!(err = %err, "failed to emit terminal notification");
                }
            }
            shell::ClientShellNotificationEffect::System {
                title,
                body,
                command,
                target,
            } => {
                if let (Some((program, payload)), Some(click)) = (command, &target) {
                    let click = click.clone();
                    let event_tx = event_tx.clone();
                    tokio::spawn(async move {
                        let mut command = tokio::process::Command::new(&program);
                        match run_notification_command(&mut command, &payload).await {
                            Ok(true) => {
                                let _ = event_tx
                                    .send(ClientLoopEvent::NotificationActivated(click))
                                    .await;
                            }
                            Ok(false) => {}
                            Err(err) => {
                                warn!(%err, ?program, "using native notification");
                                deliver_native(&title, body.as_deref(), Some(click), &event_tx);
                            }
                        }
                    });
                } else {
                    deliver_native(&title, body.as_deref(), target, event_tx);
                }
            }
        }
    }
}

fn deliver_native(
    title: &str,
    body: Option<&str>,
    _target: Option<shell::ClientSystemNotificationTarget>,
    _event_tx: &tokio::sync::mpsc::Sender<ClientLoopEvent>,
) {
    #[cfg(windows)]
    let result = show_system_notification(title, body, _target, _event_tx);
    #[cfg(not(windows))]
    let result = crate::platform::show_desktop_notification(title, body);
    if let Err(err) = result {
        warn!(%err, "failed to emit system notification");
    }
}

#[cfg(windows)]
fn show_system_notification(
    title: &str,
    body: Option<&str>,
    target: Option<shell::ClientSystemNotificationTarget>,
    event_tx: &tokio::sync::mpsc::Sender<ClientLoopEvent>,
) -> io::Result<bool> {
    let Some(target) = target else {
        return show_untargeted_system_notification(title, body);
    };
    let key = serde_json::to_string(&(
        &target.endpoint_id.storage_key(),
        &target.boot_id,
        &target.pane_id,
    ))
    .map_err(io::Error::other)?;
    let event_tx = event_tx.clone();
    let runtime = tokio::runtime::Handle::current();
    let title = title.to_owned();
    let body = body.map(str::to_owned);
    queue_system_notification(move || {
        crate::platform::show_actionable_desktop_notification(
            &title,
            body.as_deref(),
            key,
            std::sync::Arc::new(move || {
                let event_tx = event_tx.clone();
                let target = target.clone();
                // Never block a native callback: WinRT can dispatch it while Show is awaited.
                runtime.spawn(async move {
                    let _ = event_tx
                        .send(ClientLoopEvent::NotificationActivated(target))
                        .await;
                });
            }),
        )
    })
}

pub(super) fn handle_notify(
    kind: NotifyKind,
    message: &str,
    body: Option<&str>,
    sound_config: &crate::config::SoundConfig,
) {
    handle_notify_with_notifiers(
        kind,
        message,
        body,
        sound_config,
        crate::terminal_notify::show_notification,
        show_untargeted_system_notification,
    );
}

pub(super) fn handle_notify_with_notifiers(
    kind: NotifyKind,
    message: &str,
    body: Option<&str>,
    sound_config: &crate::config::SoundConfig,
    mut show_terminal_notification: impl FnMut(&str, Option<&str>) -> io::Result<bool>,
    mut show_system_notification: impl FnMut(&str, Option<&str>) -> io::Result<bool>,
) {
    match kind {
        NotifyKind::Sound => {
            let Some(sound) = sound_from_notify_message(message) else {
                warn!(
                    message = message,
                    "received unknown sound notification from server"
                );
                return;
            };
            if sound_config.enabled {
                crate::sound::play(sound, sound_config);
            }
        }
        NotifyKind::Toast => {
            debug!(
                message = message,
                "received terminal toast notification from server"
            );
            if let Err(err) = show_terminal_notification(message, body) {
                warn!(err = %err, "failed to emit terminal notification");
            }
        }
        NotifyKind::SystemToast => {
            debug!(
                message = message,
                "received system toast notification from server"
            );
            if let Err(err) = show_system_notification(message, body) {
                warn!(err = %err, "failed to emit system notification");
            }
        }
    }
}

pub(super) fn sound_from_notify_message(message: &str) -> Option<crate::sound::Sound> {
    match message {
        "agent done" => Some(crate::sound::Sound::Done),
        "agent attention" => Some(crate::sound::Sound::Request),
        _ => None,
    }
}

#[cfg(all(test, unix))]
mod command_tests {
    use super::*;
    use tokio::process::Command;

    #[tokio::test]
    async fn notification_command_distinguishes_click_dismissal_and_launch_failure() {
        let mut shell = Command::new("/bin/sh");
        shell.args([
            "-c",
            r#"test "$(cat)" = '{"preview":"$HOME & <text>"}' && exit 10; exit 0"#,
        ]);
        assert!(
            run_notification_command(&mut shell, br#"{"preview":"$HOME & <text>"}"#)
                .await
                .unwrap()
        );
        assert!(!run_notification_command(&mut shell, b"{}").await.unwrap());
        // A failure after launch must not cause another notification.
        assert!(
            !run_notification_command(&mut Command::new("/bin/false"), b"")
                .await
                .unwrap()
        );
        assert!(
            run_notification_command(&mut Command::new("/dev/null"), b"")
                .await
                .is_err()
        );
        let mut early_click = Command::new("/bin/sh");
        assert!(run_notification_command(
            early_click.args(["-c", "exit 10"]),
            &vec![0; 1024 * 1024]
        )
        .await
        .unwrap());
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    #[tokio::test(flavor = "current_thread")]
    async fn native_delivery_keeps_client_responsive_and_preserves_replacement_order() {
        let (started, ready) = tokio::sync::oneshot::channel();
        let (release, wait) = std::sync::mpsc::channel();
        queue_system_notification(move || {
            let _ = started.send(());
            wait.recv_timeout(std::time::Duration::from_secs(5))
                .map_err(io::Error::other)?;
            Ok(true)
        })
        .expect("queued first notification");
        ready.await.expect("notification worker started");
        let (finished, mut second) = tokio::sync::oneshot::channel();
        queue_system_notification(move || {
            let _ = finished.send(());
            Ok(true)
        })
        .expect("queued replacement");
        tokio::task::yield_now().await;
        assert_eq!(
            second.try_recv(),
            Err(tokio::sync::oneshot::error::TryRecvError::Empty)
        );
        // This send must run while native delivery is still waiting.
        release.send(()).expect("client loop remained responsive");
        second.await.expect("replacement delivered after original");
    }
}
