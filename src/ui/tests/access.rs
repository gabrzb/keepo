use super::*;

#[test]
fn unlocks_by_typing_and_forgets_everything_on_lock() {
    let mut app = App::open(demo::items());
    app.click("lock");
    assert_eq!(app.state().screen, Screen::Login);
    assert!(app.state().session.is_none());

    app.type_into("password", OTHER);
    app.press(Key::Enter);
    app.settle();
    assert!(app.state().session.is_none() && app.state().view.login_failed);
    assert!(app.state().view.form.password.text.is_empty());

    app.type_into("password", PASSWORD);
    app.press(Key::Enter);
    app.settle();
    assert_eq!(app.state().screen, Screen::Page(Page::Home));
    assert_eq!(app.state().session.as_ref().unwrap().total(None), 9);
}

#[test]
fn repeated_mistakes_make_the_user_wait() {
    let mut app = App::open(Vec::new());
    app.click("lock");
    for _ in 0..3 {
        app.type_into("password", OTHER);
        app.press(Key::Enter);
        app.settle();
    }
    assert!(app.state().seconds_to_retry() > 0);
    app.type_into("password", PASSWORD);
    app.press(Key::Enter);
    assert_eq!(app.state().jobs.running, 0, "no attempt may start during the wait");
}

#[test]
fn locks_after_the_idle_time() {
    let mut app = App::open(demo::items());
    app.rt.update(|s, _| {
        s.settings.lock_after_minutes = None;
        s.last_activity = Timestamp::now() - SignedDuration::from_hours(24);
    });
    app.settle();
    assert!(app.state().session.is_some(), "never means never");
    app.rt.update(|s, _| {
        s.settings.lock_after_minutes = Some(5);
        s.last_activity = Timestamp::now() - SignedDuration::from_mins(4);
    });
    app.settle();
    assert!(app.state().session.is_some());
    app.rt.update(|s, _| s.last_activity = Timestamp::now() - SignedDuration::from_mins(5));
    app.settle();
    assert!(app.state().session.is_none());
}

#[test]
fn changes_the_master_password_and_restores_an_old_backup() {
    let mut app = App::open(demo::items());
    let backup = {
        let session = app.state().session.as_ref().unwrap();
        session.vault().back_up(&app.dir.0, Timestamp::now()).unwrap()
    };
    app.rt.update(|s, _| {
        s.ask(crate::ui::dialog::Dialog::ChangePassword);
        s.view.form.password = TextEdit::new(PASSWORD).secure();
        s.view.form.new = TextEdit::new(OTHER).secure();
        s.view.form.repeat = TextEdit::new(OTHER).secure();
    });
    app.frame();
    app.click("dialog-confirm");
    app.settle();
    let path = app.state().path.clone();
    assert!(Vault::open(&path, OTHER).is_ok() && Vault::open(&path, PASSWORD).is_err());

    app.rt.update(move |s, _| {
        s.ask_restore(backup);
        s.view.form.password = TextEdit::new(PASSWORD).secure();
    });
    app.frame();
    app.click("dialog-confirm");
    app.settle();
    assert_eq!(app.state().screen, Screen::Login);
    assert!(app.notice().contains("O cofre anterior ficou em"), "{}", app.notice());
    assert!(Vault::open(&path, PASSWORD).is_ok());
}

#[test]
fn a_password_changed_after_the_vault_locks_leaves_the_login_alone() {
    let mut app = App::open(demo::items());
    app.rt.update(|s, tx| {
        s.ask(Dialog::ChangePassword);
        s.view.form.password = TextEdit::new(PASSWORD).secure();
        s.view.form.new = TextEdit::new(OTHER).secure();
        s.view.form.repeat = TextEdit::new(OTHER).secure();
        s.confirm(tx);
        s.computer_locked(tx);
        s.view.form.password = TextEdit::new("já digitada").secure();
    });
    app.settle();
    assert_eq!(app.state().view.form.password.text, "já digitada");
    assert!(app.notice().contains("Senha do cofre trocada"), "{}", app.notice());
}

#[test]
fn preferences_that_cannot_be_read_are_never_saved_over() {
    let mut app = App::new();
    let folder = app.dir.0.clone();
    app.rt.update(move |s, _| {
        s.settings_path = None;
        s.load_settings(folder);
        assert!(s.settings_path.is_none());
    });
    assert!(app.notice().contains("preferências não foram lidas"));
}

#[test]
fn deleting_a_vault_asks_for_its_name_and_forgets_it() {
    let mut app = App::open(demo::items());
    let path = app.state().path.clone();
    let delete = |app: &mut App, name: &'static str| {
        app.rt.update(move |s, _| {
            s.ask(Dialog::DeleteVault);
            s.view.form.name = TextEdit::new(name);
        });
        app.frame();
        app.click("dialog-confirm");
        app.settle();
    };
    delete(&mut app, "Outro");
    assert!(path.exists() && app.state().session.is_some());
    delete(&mut app, "Casa Aroeira");
    assert!(!path.exists() && app.state().session.is_none() && !app.state().view.busy);
    assert_eq!(app.state().screen, Screen::Vaults);
    assert!(app.state().settings.vaults.is_empty());
}

#[test]
fn the_list_of_vaults_tells_which_files_are_gone() {
    let mut app = App::new();
    app.rt.update(|s, _| {
        s.settings.remember(std::path::Path::new("/nowhere/Casa.keepo"));
        s.show(Screen::Vaults);
    });
    app.settle();
    let label = |app: &App| app.rt.elements().into_iter().find(|e| e.key.as_deref() == Some("vault-0")).unwrap().label;
    assert!(format!("{:?}", label(&app)).contains("Arquivo não encontrado"));
}

#[test]
fn a_new_vault_needs_a_strong_password_typed_twice() {
    let mut app = App::new();
    app.click("create");
    app.type_into("name", "Casa");
    app.type_into("new", "123456");
    let ticked = |app: &App| {
        let labels = app.rt.elements().into_iter().filter_map(|shown| shown.label);
        labels.filter(|label| label.ends_with(": cumprido")).collect::<Vec<_>>()
    };
    assert_eq!(ticked(&app), ["Número: cumprido"]);
    app.click("save");
    assert!(app.notice().starts_with("Senha fraca"));
    let target = app.dir.0.join("nova");
    let _ = Vault::create_with(&app.dir.0.join("outro.keepo"), PASSWORD, LIGHT).unwrap();
    app.rt.update(move |s, _| {
        s.view.form.new = TextEdit::new(PASSWORD).secure();
        s.create_at(target);
    });
    app.settle();
    assert_eq!(app.state().path, app.dir.0.join("nova.keepo"));
    assert_eq!(app.state().screen, Screen::Page(Page::Home));
}

#[test]
fn leaving_while_a_vault_opens_drops_the_result() {
    let mut app = App::open(demo::items());
    app.click("lock");
    app.type_into("password", PASSWORD);
    app.press(Key::Enter);
    app.poll();
    app.frame();
    app.click("other");
    app.settle();
    assert!(app.state().session.is_none() && !app.state().view.busy);
    assert_eq!(app.state().screen, Screen::Vaults);
}

#[test]
fn moving_the_pointer_counts_as_use() {
    let mut app = App::open(demo::items());
    let old = Timestamp::now() - SignedDuration::from_mins(3);
    app.rt.update(move |s, _| s.last_activity = old);
    app.frame();
    let (x, y) = app.rt.find("page-Backup").unwrap();
    app.rt.pointer_move(x, y);
    app.frame();
    assert!(app.state().last_activity > old);
}

#[test]
fn a_vault_opens_on_the_chosen_page() {
    let mut app = App::open(demo::items());
    let mut reopen_from = |start, page| {
        app.rt.update(move |s, tx| {
            s.settings.start = start;
            s.go(Screen::Page(page), tx);
            s.lock(tx);
        });
        app.frame();
        app.type_into("password", PASSWORD);
        app.press(Key::Enter);
        app.settle();
        let made = app.state().session.as_ref().unwrap().generated.chars().count();
        (app.state().screen, Settings::load(&app.dir.0.join("settings.json")).unwrap().last_page, made)
    };
    assert_eq!(reopen_from(Start::Home, Page::Security), (Screen::Page(Page::Home), Page::Home, 0));
    let passwords = Page::Kind(Kind::Password);
    assert_eq!(reopen_from(Start::Passwords, Page::Security), (Screen::Page(passwords), Page::Home, 0));
    assert_eq!(reopen_from(Start::LastPage, Page::Generator), (Screen::Page(Page::Generator), Page::Generator, 18));
}

#[test]
fn minimizing_locks_only_when_asked() {
    let mut app = App::open(demo::items());
    app.rt.update(|s, tx| s.minimized(tx));
    assert!(app.state().session.is_some());
    app.click("page-Segurança");
    app.rt.update(|s, _| s.settings.lock_on_minimize = true);
    app.rt.update(|s, tx| s.minimized(tx));
    assert!(app.state().session.is_none());
    assert_eq!(app.state().screen, Screen::Login);
}

#[test]
fn a_key_file_guards_the_vault_until_it_is_dropped() {
    let mut app = App::open(demo::items());
    let key = app.dir.0.join("casa.key");
    let dialog = |app: &mut App, on: bool, password: &'static str| {
        let key = key.clone();
        app.rt.update(move |s, _| {
            s.ask(if on { Dialog::AddKeyFile } else { Dialog::RemoveKeyFile });
            s.view.form.password = TextEdit::new(password).secure();
            if on { s.add_key_file(key) } else { s.remove_key_file() }
        });
        app.settle();
        (app.state().view.dialog.is_some(), app.state().session.as_ref().unwrap().has_key_file, key_exists(app))
    };
    fn key_exists(app: &App) -> bool {
        app.dir.0.join("casa.key").exists()
    }
    assert_eq!(dialog(&mut app, true, OTHER), (true, false, false));
    assert_eq!(dialog(&mut app, true, PASSWORD), (false, true, true));

    let enter = |app: &mut App| {
        app.type_into("password", PASSWORD);
        app.press(Key::Enter);
        app.settle();
        app.state().session.is_some()
    };
    app.click("lock");
    assert!(app.rt.find("key-file").is_some());
    let moved = app.dir.0.join("moved.key");
    fs::rename(&key, &moved).unwrap();
    assert!(!enter(&mut app));
    assert!(app.notice().starts_with("Arquivo-chave indisponível"), "{}", app.notice());
    let chosen = moved.clone();
    app.rt.update(move |s, tx| {
        s.view.form.password.clear();
        s.view.form.key_file = Some(chosen);
        tx.animated();
    });
    app.frame();
    assert!(enter(&mut app));
    assert_eq!(Settings::load(&app.dir.0.join("settings.json")).unwrap().vaults[0].key_file, Some(moved));

    fs::remove_file(app.dir.0.join("moved.key")).unwrap();
    assert_eq!(dialog(&mut app, false, OTHER), (true, true, false));
    assert_eq!(dialog(&mut app, false, PASSWORD), (false, false, false));
    app.click("lock");
    assert!(app.rt.find("key-file").is_none());
    assert!(enter(&mut app));
}

#[test]
fn without_file_paths_a_vault_is_created_copied_out_and_brought_back() {
    let mut app = App::new();
    let (phone, outside) = (app.dir.0.join("app"), app.dir.0.join("Casa copiada.keepo"));
    fs::create_dir(&phone).unwrap();
    let folder = phone.clone();
    app.rt.update(move |s, tx| {
        s.app_folder = Some(folder);
        s.show(Screen::Create);
        s.view.form.name = TextEdit::new("Casa");
        s.view.form.new = TextEdit::new(PASSWORD).secure();
        s.view.form.repeat = TextEdit::new(PASSWORD).secure();
        s.create(tx);
    });
    app.settle();
    assert_eq!(app.state().path, phone.join("Casa.keepo"));

    fs::write(&outside, "").unwrap();
    let copy = rune::FileHandle::from_path(&outside);
    app.rt.update(move |s, _| s.save_copy(copy));
    app.settle();
    assert_eq!(app.notice(), "Cópia gravada");

    let (copy, folder) = (rune::FileHandle::from_path(&outside), phone.clone());
    app.rt.update(move |s, tx| {
        s.go(Screen::Login, tx);
        s.bring_vault(copy, folder);
    });
    app.settle();
    assert_eq!(app.state().path, phone.join("Casa copiada.keepo"));
    app.type_into("password", PASSWORD);
    app.press(Key::Enter);
    app.settle();
    assert!(app.state().session.is_some());

    let folder = phone.clone();
    let taken = rune::FileHandle::from_bytes("Casa.keepo", b"other".to_vec());
    let before = fs::read(phone.join("Casa.keepo")).unwrap();
    app.rt.update(move |s, _| s.bring_vault(taken, folder));
    assert!(app.notice().contains("Já existe"));
    assert_eq!(fs::read(phone.join("Casa.keepo")).unwrap(), before);

    let junk = rune::FileHandle::from_bytes("foto.jpg", b"not a vault".to_vec());
    let folder = phone.clone();
    app.rt.update(move |s, _| s.bring_vault(junk, folder));
    app.settle();
    assert!(app.state().view.notice.as_ref().unwrap().error);
    assert_eq!(fs::read_dir(&phone).unwrap().count(), 2);
}

#[test]
fn the_file_picker_of_a_phone_does_not_lock_the_vault() {
    let mut app = App::open(demo::items());
    let folder = app.dir.0.clone();
    app.rt.update(move |s, tx| {
        s.app_folder = Some(folder);
        s.settings.lock_on_minimize = true;
        s.picking = true;
        s.minimized(tx);
    });
    assert!(app.state().session.is_some());
    app.rt.update(|s, tx| {
        s.picked(Ok::<Option<()>, String>(None));
        s.minimized(tx);
    });
    assert!(app.state().session.is_none());
}
