use super::*;
fn app() -> Recovery {
    let (mut app, _) = Recovery::new(true);
    app.busy = false;
    app.authenticated = true;
    app.page = Page::Files;
    app.drive = "demo".into();
    app.browser.set_entries(vec![
        FileEntry::file("/home/admin/a", "a", 1),
        FileEntry::file("/home/admin/b", "b", 2),
    ]);
    app.refresh_views();
    app
}
#[test]
fn deletion_requires_explicit_confirmation() {
    let mut a = app();
    a.selected.insert("/home/admin/a".into());
    let _ = a.manager_update(Event::Action(false, "delete".into()));
    assert!(a.fm.dialog.is_some());
    assert!(!a.busy);
    let _ = a.manager_update(Event::Dismiss);
    assert!(!a.busy);
    assert!(a.fm.dialog.is_none());
    let _ = a.manager_update(Event::Action(false, "delete".into()));
    let _ = a.manager_update(Event::Confirm);
    assert!(a.busy);
    assert_eq!(a.action, "files_manager_plan");
    assert_eq!(a.fm.operation, "delete");
}
