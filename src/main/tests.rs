use super::*;
#[test]
fn password_events_are_redacted_and_account_changes_retire_browse_credentials() {
    let event = password_message("fixture-private-value".into());
    assert!(!format!("{event:?}").contains("fixture-private-value"));
    let (mut state, _) = Recovery::new(true);
    state.user = "first-admin".into();
    let _ = state.update(event);
    state.authenticated = true;
    state.revealed = true;
    let (sender, _receiver) = tokio::sync::mpsc::unbounded_channel();
    state.fm.browse = Some(sender);
    let _ = state.update(Msg::User("second-admin".into()));
    assert!(state.password.is_empty());
    assert!(!state.authenticated && !state.revealed && state.fm.browse.is_none());
}
#[test]
fn home_actions_require_authentication() {
    let (mut s, _) = Recovery::new(true);
    s.busy = false;
    let _ = s.update(Msg::Go(Page::Files));
    assert_eq!(s.page, Page::Auth);
    assert!(!s.authenticated);
    let _ = s.update(Msg::Back);
    let _ = s.update(Msg::Terminal);
    assert_eq!(s.page, Page::Auth);
    assert!(s.terminal_after_auth);
}
#[test]
fn close_leaves_only_the_desktop_window_and_never_a_running_task() {
    let installed = Some(std::ffi::OsStr::new("installed"));
    assert!(opened_on_desktop(installed, false));
    assert!(!opened_on_desktop(installed, true));
    assert!(!opened_on_desktop(None, false));
    let (mut s, _) = Recovery::new(true);
    s.on_desktop = true;
    let window = iced::window::Id::unique();
    let _ = s.update(Msg::WindowState(ShellWindowEvent::Opened(window)));
    s.busy = true;
    assert_eq!(s.update(Msg::Window(WindowCommand::Close)).units(), 0);
    s.busy = false;
    assert!(s.update(Msg::Window(WindowCommand::Close)).units() > 0);
    assert_eq!(s.page, Page::Home);
}
#[test]
fn no_implicit_restore_or_copy() {
    let (mut s, _) = Recovery::new(true);
    s.on_desktop = false;
    s.busy = false;
    let _ = s.update(Msg::Restore);
    let _ = s.update(Msg::Copy);
    assert!(!s.busy);
    s.page = Page::Snapshots;
    s.busy = true;
    let _ = s.update(Msg::Window(WindowCommand::Close));
    assert_eq!(s.page, Page::Snapshots);
    assert!(s.busy);
    s.busy = false;
    let _ = s.update(Msg::Window(WindowCommand::Close));
    assert_eq!(s.page, Page::Power);
    assert_eq!(s.power_return, Page::Snapshots);
    s.page = Page::Snapshots;
    s.snapshot = Some(0);
    s.details = json!({"changes": []});
    s.state = json!({"runs": {}, "activations": {}});
    let original = s.state.clone();
    let _ = s.update(Msg::Back);
    let _ = s.update(Msg::Restore);
    assert_eq!(s.page, Page::Snapshots);
    assert!(s.snapshot.is_none() && s.details.is_null() && !s.busy);
    assert_eq!(s.state, original);
}
#[test]
fn locked_disk_prompts_for_unlock_and_clears_secret_after_success() {
    let event = unlock_passphrase_message("secret-recovery-key".into());
    assert!(!format!("{event:?}").contains("secret-recovery-key"));
    let (mut s, _) = Recovery::new(true);
    let _ = s.update(Msg::Backend(backend::Event::Done(
        "accounts".into(),
        Ok(json!({
            "accounts": [],
            "disk_locked": true,
            "has_recovery_key": true,
        })),
    )));
    assert!(s.disk_locked && s.has_recovery_key && s.accounts.is_empty());
    let _ = s.update(Msg::Go(Page::Snapshots));
    assert_eq!(s.page, Page::Auth);
    assert_eq!(s.heading().1, crate::i18n::label("Unlock encrypted disk"));
    let _ = s.update(event);
    assert_eq!(s.unlock_passphrase.as_str(), "secret-recovery-key");
    let _ = s.update(Msg::UnlockDisk);
    assert!(s.busy && s.action == "unlock");
    let _ = s.update(Msg::Backend(backend::Event::Done(
        "unlock".into(),
        Ok(json!({
            "unlocked": true,
            "accounts": [{"name": "alice", "label": "Alice"}],
            "disk_locked": false,
            "has_recovery_key": false,
        })),
    )));
    assert!(!s.disk_locked && s.unlock_passphrase.is_empty());
    assert_eq!(s.user, "alice");
    assert_eq!(s.heading().1, crate::i18n::label("Unlock recovery tools"));
}
#[test]
fn confirmation_action_requires_finishable_receipts() {
    let (mut s, _) = Recovery::new(true);
    let plan = "a".repeat(64);
    let intent = "b".repeat(64);
    s.state = json!({
        "activations": {
            "rjob-1": {"phase": "selected", "intent": {"intent_sha256": intent}, "selection": {"flavor": "linux"}},
            "rjob-2": {"phase": "selected", "intent": {"intent_sha256": intent}, "selection": {"flavor": "linux"}},
        },
        "runs": {
            "rjob-1": {"phase": "running", "plan_sha256": plan, "flavor": "linux", "result": null},
            "rjob-2": {"phase": "failed", "plan_sha256": plan, "flavor": "linux", "result": {"error": "failed"}},
        },
        "workflows": {
            "rjob-1": {"state": "running", "action": "select", "plan_sha256": plan, "flavor": "linux", "activation_sha256": intent},
            "rjob-2": {"state": "running", "action": "publish", "plan_sha256": plan, "flavor": "linux", "activation_sha256": intent},
        },
    });
    let (finishable, blocked) = s.pending_activations();
    assert_eq!(finishable, vec!["rjob-1"]);
    assert!(blocked);

    s.state["finishable"] = json!([]);
    let (finishable, blocked) = s.pending_activations();
    assert!(finishable.is_empty());
    assert!(blocked);
}
