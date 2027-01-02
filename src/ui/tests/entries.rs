use super::*;

#[test]
fn creates_edits_and_deletes_an_entry_with_the_interface() {
    let mut app = App::open(Vec::new());
    app.rt.update(|s, tx| s.go(Screen::Page(Page::Kind(Kind::Password)), tx));
    app.frame();
    app.click("new");
    app.click("save");
    assert_eq!(app.notice(), "Dê um nome ao registro");
    app.type_into("name", "Gmail");
    app.type_into("secret", "tR7#kQ2v-Lx9dK4p");
    app.type_into("notes", "um");
    app.press(Key::Enter);
    app.press(Key::Text("dois".into()));
    app.click("save");
    let path = app.state().path.clone();
    let session = app.state().session.as_ref().unwrap();
    let (id, entry) = session.entries().next().unwrap();
    let id = *id;
    assert_eq!(entry.name, "Gmail");
    assert!(matches!(&entry.content, Content::Password { password, notes, .. }
        if password.as_str() == "tR7#kQ2v-Lx9dK4p" && notes.as_str() == "um\ndois"));

    app.click("opened-edit");
    app.click("editor-generate");
    app.click("save");
    let on_disk = Vault::open(&path, PASSWORD).unwrap().items().unwrap();
    assert_eq!(on_disk.len(), 1);
    let Item::Entry(entry) = &on_disk[0].1 else { panic!() };
    assert!(matches!(&entry.content, Content::Password { password, .. } if password.len() == 18));

    app.rt.update(move |s, _| s.session.as_mut().unwrap().open_entry(id, false));
    app.frame();
    app.click("opened-delete");
    app.click("dialog-confirm");
    let left = Vault::open(&path, PASSWORD).unwrap().items().unwrap();
    assert!(matches!(left.as_slice(), [(_, Item::Entry(entry))] if entry.deleted.is_some()));
}

#[test]
fn imports_a_csv_after_showing_the_numbers() {
    let mut app = App::open(demo::items());
    let csv = app.dir.0.join("chrome.csv");
    fs::write(&csv, "name,url,username,password,note\nNovo,https://novo.example,ana,Zk4!uT8p-Wm3xQ,\n").unwrap();
    app.rt.update(move |s, _| s.read_csv(rune::FileHandle::from_path(csv)));
    app.settle();
    assert_eq!(app.state().session.as_ref().unwrap().total(None), 9);
    app.click("dialog-confirm");
    assert_eq!(app.state().session.as_ref().unwrap().total(None), 10);
    assert!(app.notice().contains("apague o arquivo"));
}

#[test]
fn deleting_a_folder_keeps_its_entries() {
    let mut app = App::open(demo::items());
    app.rt.update(|s, _| s.ask(crate::ui::dialog::Dialog::DeleteFolder([200; 16], Kind::Password)));
    app.frame();
    app.click("dialog-confirm");
    let session = app.state().session.as_ref().unwrap();
    assert_eq!(session.total(None), 9);
    assert!(session.entry(&[1; 16]).unwrap().folder.is_none());
}

#[test]
fn a_moved_entry_keeps_its_strength_and_a_new_password_is_rated() {
    let mut app = App::open(demo::items());
    app.rt.update(|s, _| {
        s.move_entries(&[[3; 16], [7; 16]].into(), Some([200; 16]));
        let warned = |s: &State, n: u8| s.session.as_ref().unwrap().problems.contains_key(&[n; 16]);
        assert!(!warned(s, 3) && warned(s, 7));
        let mut weak = s.session.as_ref().unwrap().entry(&[3; 16]).unwrap().clone();
        if let Content::Password { password, .. } = &mut weak.content {
            *password = Zeroizing::new("marina2024".into());
        }
        s.apply(vec![([3; 16], Item::Entry(weak))], &[]);
        assert!(warned(s, 3));
    });
}

#[test]
fn an_old_password_warns_until_it_changes_or_the_warning_is_off() {
    let mut items = demo::items();
    for (id, item) in &mut items {
        if let (Item::Entry(entry), [3, ..]) = (item, id) {
            entry.password_set = Some(1_700_000_000);
        }
    }
    let mut app = App::open(items);
    let warned = |app: &App| app.state().session.as_ref().unwrap().problems.contains_key(&[3; 16]);
    assert!(warned(&app));
    app.click("page-Preferências");
    assert!(app.rt.find("warn-old").is_none());
    app.click("preferences-tab-Segurança");
    app.click("warn-old");
    assert!(!warned(&app));
    assert!(!Settings::load(&app.dir.0.join("settings.json")).unwrap().warn_old_passwords);
    app.click("warn-old");
    assert!(warned(&app));

    let mut edit = |change: fn(&mut State)| {
        app.rt.update(move |s, tx| {
            s.edit_entry([3; 16], tx);
            change(s);
            s.save_editor(tx);
        });
        warned(&app)
    };
    assert!(edit(|s| s.editor.name = TextEdit::new("Banco")), "a new name does not renew the password");
    assert!(!edit(|s| s.editor.secret = TextEdit::new("fJ4+tiE9r-Lz7hKz").secure()));
}

#[test]
fn a_two_factor_key_is_checked_saved_and_shows_its_code() {
    let mut app = App::open(demo::items());
    app.click("page-Senhas");
    let mut save = |key: &'static str| {
        app.rt.update(move |s, tx| {
            if !s.editor.active {
                s.edit_entry([3; 16], tx);
            }
            s.editor.totp = TextEdit::new(key).secure();
            s.save_editor(tx);
        });
        app.settle();
        (app.state().editor.active, app.rt.find("one-time-code").is_some())
    };
    assert_eq!(save("não é chave"), (true, false));
    assert_eq!(save(" gezd gnbv gy3t qojq "), (false, true));
    app.click("copy-code");
    assert!(app.notice().starts_with("Código copiado"));
    let on_disk = Vault::open(&app.state().path, PASSWORD).unwrap().items().unwrap();
    assert!(on_disk.iter().any(|(_, item)| matches!(item, Item::Entry(entry) if entry.content.totp().is_some())));
}

#[test]
fn an_entry_dropped_on_a_row_joins_its_folder() {
    let mut app = App::open(demo::items());
    app.rt.update(|s, tx| s.go(Screen::Page(Page::Kind(Kind::Password)), tx));
    app.frame();
    let center = |app: &App, n: u8| {
        let [x, y, _, h] = app.rt.presented(&format!("entry-{}", crate::ui::format::hex(&[n; 16]))).unwrap().0;
        (x + 200.0, y + h / 2.0)
    };
    let folder = |app: &App, n: u8| app.state().session.as_ref().unwrap().entry(&[n; 16]).unwrap().folder;
    let (from, to) = (center(&app, 1), center(&app, 3));
    assert_ne!(folder(&app, 1), folder(&app, 3));
    app.rt.pointer_down(from.0, from.1);
    for step in 1..=5 {
        let along = step as f32 / 5.0;
        app.rt.pointer_move(from.0, from.1 + (to.1 - from.1) * along);
        app.rt.frame(0.02);
    }
    app.rt.pointer_up(to.0, to.1);
    app.frame();
    assert_eq!(folder(&app, 1), folder(&app, 3));
}

#[test]
fn a_shown_password_hides_itself_but_a_note_stays() {
    let mut app = App::open(demo::items());
    for (n, seconds, still_shown) in [(3, 29, true), (3, 31, false), (8, 31, true)] {
        app.rt.update(move |s, _| {
            let session = s.session.as_mut().unwrap();
            session.open_entry([n; 16], true);
            session.shown_at = Timestamp::now() - SignedDuration::from_secs(seconds);
        });
        app.settle();
        assert_eq!(app.state().session.as_ref().unwrap().shown, still_shown, "{n} after {seconds} s");
    }
}

#[test]
fn lists_follow_the_chosen_order() {
    let mut items = demo::items();
    for (id, item) in &mut items {
        if let (Item::Entry(entry), [5, ..]) = (item, id) {
            entry.updated += 60;
        }
    }
    let app = App::open(items);
    let session = app.state().session.as_ref().unwrap();
    let first = |order| screens::entries::found(session, Some(Kind::Password), "", order)[0].1.name.clone();
    assert_eq!(first(Order::Name), "Academia Vértice");
    assert_eq!(first(Order::Recent), "Correios");
}

#[test]
fn changing_a_password_keeps_the_old_one_until_it_is_cleared() {
    let mut app = App::open(demo::items());
    let id = [3; 16];
    let history = |app: &App| -> Vec<String> {
        let entry = app.state().session.as_ref().unwrap().entry(&id).unwrap();
        entry.history.iter().map(|old| old.password.to_string()).collect()
    };
    for secret in ["primeira-nova", "segunda-nova"] {
        app.rt.update(move |s, tx| {
            s.edit_entry(id, tx);
            s.editor.secret = TextEdit::new(secret).secure();
            s.save_editor(tx);
        });
    }
    app.rt.update(move |s, tx| {
        s.edit_entry(id, tx);
        s.editor.name = TextEdit::new("Banco");
        s.save_editor(tx);
    });
    assert_eq!(history(&app), ["primeira-nova", "tR7#kQ2v-Lx9dK4p"]);
    let on_disk = Vault::open(&app.state().path, PASSWORD).unwrap().items().unwrap();
    assert!(on_disk.iter().any(|(n, item)| *n == id && matches!(item, Item::Entry(entry) if entry.history.len() == 2)));

    app.rt.update(|s, tx| s.go(Screen::Page(Page::Kind(Kind::Password)), tx));
    app.rt.update(move |s, _| s.session.as_mut().unwrap().open_entry(id, false));
    app.frame();
    app.click("opened-history");
    app.click("dialog-confirm");
    assert!(history(&app).is_empty());
}

#[test]
fn the_trash_hides_restores_and_finally_drops_entries() {
    let mut app = App::open(demo::items());
    let ids = |app: &App| -> Vec<u8> {
        let on_disk = Vault::open(&app.state().path, PASSWORD).unwrap().items().unwrap();
        on_disk.iter().map(|(id, _)| id[0]).collect()
    };
    let used = |app: &App| app.state().session.as_ref().unwrap().total(None);
    app.rt.update(|s, _| {
        s.session.as_mut().unwrap().open_entry([5; 16], true);
        for n in [2, 5, 7] {
            assert!(s.trash_entry([n; 16]));
        }
        let session = s.session.as_ref().unwrap();
        assert!(session.open.is_none() && session.used.is_empty());
        assert!(session.problems.is_empty());
    });
    assert_eq!(used(&app), 6);
    app.frame();
    app.click("page-Lixeira");
    let key = |n: u8, button: &str| format!("deleted-{}/{button}", crate::ui::format::hex(&[n; 16]));

    app.click(&key(5, "restore"));
    assert_eq!(used(&app), 7);
    app.click(&key(2, "purge"));
    assert!(ids(&app).contains(&2), "purging asks first");
    app.click("dialog-confirm");
    assert!(!ids(&app).contains(&2) && ids(&app).contains(&7));

    app.rt.update(|s, _| {
        let mut entry = s.session.as_ref().unwrap().entry(&[7; 16]).unwrap().clone();
        entry.deleted = entry.deleted.map(|at| at - 30 * 24 * 60 * 60);
        s.apply(vec![([7; 16], Item::Entry(entry))], &[]);
    });
    assert!(ids(&app).contains(&7));
    app.click("page-Senhas");
    app.click("page-Lixeira");
    assert!(!ids(&app).contains(&7), "thirty days are over");

    app.rt.update(|s, _| assert!(s.trash_entry([8; 16])));
    app.frame();
    app.click("empty-trash");
    app.click("dialog-confirm");
    assert!(!ids(&app).contains(&8));
    assert_eq!(used(&app), 6);
}
