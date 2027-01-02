use super::*;

#[test]
fn unsaved_work_is_not_dropped_without_asking() {
    let mut app = App::open(demo::items());
    app.click("new");
    app.type_into("name", "Rascunho");
    app.click("page-Backup");
    assert!(app.state().editor.active && app.state().view.dialog.is_some());
    app.press(Key::Escape);
    assert!(app.state().editor.active && app.state().view.dialog.is_none());
    app.click("page-Backup");
    app.click("dialog-confirm");
    assert_eq!(app.state().screen, Screen::Page(Page::Backup));
}

#[test]
fn locking_with_unsaved_work_keeps_a_draft_and_the_original() {
    let mut app = App::open(demo::items());
    app.rt.update(|s, tx| {
        s.edit_entry([3; 16], tx);
        s.editor.secret = TextEdit::new("metade").secure();
        s.last_activity = Timestamp::now() - SignedDuration::from_mins(5);
    });
    let path = app.state().path.clone();
    app.settle();
    assert!(app.state().session.is_none());
    let items = Vault::open(&path, PASSWORD).unwrap().items().unwrap();
    let find = |wanted: &str| {
        items.iter().find_map(|(_, item)| match item {
            Item::Entry(entry) if entry.name == wanted => match &entry.content {
                Content::Password { password, .. } => Some(password.to_string()),
                _ => None,
            },
            _ => None,
        })
    };
    assert_eq!(find("Banco Inter").as_deref(), Some("tR7#kQ2v-Lx9dK4p"));
    assert_eq!(find("Banco Inter (rascunho)").as_deref(), Some("metade"));
}

/// Starts to edit an entry of the demo vault, without saving.
#[cfg(unix)]
fn leave_unsaved(app: &mut App) {
    app.rt.update(|s, tx| {
        s.edit_entry([3; 16], tx);
        s.editor.secret = TextEdit::new("metade").secure();
    });
}

#[cfg(unix)]
fn names(path: &std::path::Path) -> Vec<String> {
    let items = Vault::open(path, PASSWORD).unwrap().items().unwrap();
    items
        .into_iter()
        .filter_map(|(_, item)| if let Item::Entry(entry) = item { Some(entry.name) } else { None })
        .collect()
}

// Windows does not replace or move an open file.
#[cfg(unix)]
#[test]
fn a_draft_is_kept_beside_what_another_program_changed_in_the_file() {
    let mut app = App::open(demo::items());
    let (path, synced) = (app.state().path.clone(), app.dir.0.join("synced"));
    fs::copy(&path, &synced).unwrap();
    let elsewhere = crate::core::testing::login("Feito em outro lugar", "x");
    Vault::open(&synced, PASSWORD).unwrap().apply(&[([99; 16], elsewhere)], &[]).unwrap();
    fs::rename(&synced, &path).unwrap();

    leave_unsaved(&mut app);
    app.rt.update(|s, tx| s.lock(tx));
    app.settle();
    let names = names(&path);
    for name in ["Banco Inter", "Banco Inter (rascunho)", "Feito em outro lugar"] {
        assert!(names.iter().any(|known| known == name), "{name}: {names:?}");
    }
}

#[cfg(unix)]
#[test]
fn a_draft_with_no_vault_to_go_to_waits_for_the_next_unlock() {
    let mut app = App::open(demo::items());
    let (path, unplugged) = (app.state().path.clone(), app.dir.0.join("unplugged"));
    fs::rename(&path, &unplugged).unwrap();
    leave_unsaved(&mut app);
    app.rt.update(|s, _| s.last_activity = Timestamp::now() - SignedDuration::from_mins(5));
    app.settle();
    assert!(app.state().session.is_none());
    assert!(app.state().view.notice.as_ref().unwrap().error, "{}", app.notice());
    assert!(app.notice().starts_with("O rascunho ainda não foi salvo"), "{}", app.notice());

    fs::rename(&unplugged, &path).unwrap();
    app.type_into("password", PASSWORD);
    app.press(Key::Enter);
    app.settle();
    assert!(app.notice().starts_with("Rascunho recuperado"), "{}", app.notice());
    assert!(app.state().sealed_drafts.is_empty());
    assert!(names(&path).iter().any(|name| name == "Banco Inter (rascunho)"));
}

#[cfg(unix)]
#[test]
fn quitting_warns_once_before_it_drops_a_draft() {
    let mut app = App::open(demo::items());
    fs::rename(&app.state().path, app.dir.0.join("unplugged")).unwrap();
    leave_unsaved(&mut app);
    app.rt.update(|s, tx| assert!(!s.request_quit(tx)));
    assert!(app.state().editor.active && app.state().session.is_some());
    assert!(app.notice().starts_with("O rascunho não foi salvo"), "{}", app.notice());
    app.rt.update(|s, tx| assert!(s.request_quit(tx)));
    assert!(app.state().session.is_none());
}

#[test]
fn a_new_entry_with_only_a_username_is_unsaved_work() {
    let mut app = App::open(Vec::new());
    app.click("new");
    assert!(!app.state().editor.is_dirty());
    app.type_into("detail", "ana");
    assert!(app.state().editor.is_dirty());
    app.rt.update(|s, tx| s.new_entry(Kind::Wifi, None, tx));
    assert!(!app.state().editor.is_dirty(), "the security filled in by itself is not work");
}
