use super::*;

fn still(app: &mut App) {
    app.rt.update(|s, _| s.settings.reduce_motion = true);
    app.frame();
}

#[test]
fn typing_slides_the_key_in_and_reduced_motion_puts_it_in_place() {
    for reduced in [false, true] {
        let mut app = App::open(Vec::new());
        app.click("lock");
        if reduced {
            still(&mut app);
        }
        app.type_into("password", "a");
        app.poll();
        let key = app.state().view.unlocking.pose().key;
        assert!(key > 0.0 && (key == 1.0) == reduced, "{key}");
    }
}

#[test]
fn the_right_password_turns_the_lock_before_the_vault_shows() {
    let mut app = App::open(Vec::new());
    app.click("lock");
    app.unlock_until_it_turns();
    for _ in 0..25 {
        app.poll();
    }
    assert!(app.state().view.unlocking.pose().turn > 0.3);
    assert_eq!(app.state().screen, Screen::Login);
    app.settle();
    assert_eq!(app.state().screen, Screen::Page(Page::Home));
    assert!(app.state().view.unlocking.arriving() > 0.0, "the big key is still on its way");

    app.click("lock");
    still(&mut app);
    app.type_into("password", PASSWORD);
    app.press(Key::Enter);
    while app.state().jobs.running > 0 {
        app.poll();
    }
    assert!(app.state().session.is_some(), "reduced motion opens at once");
}

#[test]
fn a_click_or_a_key_skips_the_unlocking() {
    let mut app = App::open(Vec::new());
    app.click("lock");
    app.unlock_until_it_turns();
    app.frame();
    app.click("lock-scene");
    assert_eq!(app.state().screen, Screen::Page(Page::Home));
    assert!(!app.state().view.unlocking.covers_page());

    app.click("lock");
    app.unlock_until_it_turns();
    while app.state().session.is_none() {
        app.poll();
    }
    app.frame();
    assert!(app.state().view.unlocking.covers_page());
    app.rt.update(|s, tx| {
        assert!(s.skip_unlocking(tx) && !s.skip_unlocking(tx), "later keys reach the page");
    });
    app.frame();
    assert!(app.rt.find("film").is_none());
}

#[test]
fn a_vault_never_opens_after_the_computer_locks() {
    let mut app = App::open(demo::items());
    app.click("lock");
    app.type_into("password", PASSWORD);
    app.press(Key::Enter);
    assert!(app.state().view.busy && app.state().session.is_none());
    app.rt.update(|s, tx| s.computer_locked(tx));
    app.settle();
    assert!(app.state().session.is_none() && !app.state().view.busy);
    assert_eq!(app.state().screen, Screen::Login);
    assert!(app.state().view.form.password.text.is_empty());

    app.unlock_until_it_turns();
    app.rt.update(|s, tx| s.computer_locked(tx));
    app.settle();
    assert!(app.state().session.is_none());

    let target = app.dir.0.join("nova.keepo");
    let created = target.clone();
    app.rt.update(move |s, tx| {
        s.show(Screen::Create);
        s.view.form.new = TextEdit::new(PASSWORD).secure();
        s.create_at(created);
        s.computer_locked(tx);
    });
    app.settle();
    assert!(app.state().session.is_none() && target.exists());
    assert_eq!(app.state().screen, Screen::Vaults);
    assert_eq!(app.state().settings.vaults[0].path, target);
}

#[test]
fn leaving_while_the_lock_turns_forgets_the_vault() {
    let mut app = App::open(Vec::new());
    app.click("lock");
    app.unlock_until_it_turns();
    app.frame();
    app.click("other");
    app.settle();
    assert!(app.state().session.is_none() && !app.state().view.busy);
    assert_eq!(app.state().screen, Screen::Vaults);
}

#[test]
fn rows_slide_in_from_the_edge_and_folders_stretch() {
    let mut app = App::open(demo::items());
    app.rt.update(|s, tx| s.go(Screen::Page(Page::Kind(Kind::Password)), tx));
    let film = app.film("pin-holder", 20);
    assert!(film[0][0] < film[19][0] - 100.0 && steps(&film, 0) > 3, "{film:?}");
    app.frame();

    let key = |n: u8| format!("entry-{}", crate::ui::format::hex(&[n; 16]));
    let place = app.rt.presented(&key(1)).unwrap().0;
    app.click("folder-toggle");
    app.rt.update(|_, _| {});
    app.frame();
    let closed = app.rt.presented(&key(1)).unwrap().0;
    assert!(closed[1] < place[1]);
    let (x, y) = app.rt.find("folder-toggle").unwrap();
    app.rt.pointer_down(x, y);
    app.rt.pointer_up(x, y);
    let poll = spec().poll.unwrap();
    let mut heights = Vec::new();
    for _ in 0..25 {
        heights.extend(app.film(&key(4), 1));
        app.rt.update(move |s, tx| {
            poll(s, 0.0, tx);
        });
    }
    assert!(steps(&heights, 3) > 3, "{heights:?}");

    app.frame();
    app.rt.update(|s, tx| {
        tx.animated();
        s.move_entries(&[[1; 16]].into(), None);
    });
    let film = app.film(&key(1), 25);
    assert!(steps(&film, 1) > 3, "{film:?}");
}

#[test]
fn the_old_page_fades_away_over_the_new_one() {
    let mut app = App::open(demo::items());
    let (x, y) = app.rt.find("page-Backup").unwrap();
    app.rt.pointer_down(x, y);
    app.rt.pointer_up(x, y);
    app.rt.frame(0.02);
    assert!(app.rt.presented("Backup-false").is_some());
    let leaving = |app: &App| !app.rt.scene.exiting().is_empty();
    assert!(leaving(&app));
    app.film("Backup-false", 30);
    assert!(!leaving(&app));
}

#[test]
fn the_bolt_slides_to_the_row_of_the_current_page() {
    let mut app = App::open(demo::items());
    for name in [
        "Geral",
        "Todos os registros",
        "Senhas",
        "Notas segredo",
        "Wifi",
        "Gerador",
        "Backup",
        "Segurança",
        "Lixeira",
        "Preferências",
    ] {
        let row = format!("page-{name}");
        app.click(&row);
        assert_eq!(app.rt.presented("bolt").unwrap().0, app.rt.presented(&row).unwrap().0, "{name}");
    }
    let (x, y) = app.rt.find("page-Geral").unwrap();
    app.rt.pointer_down(x, y);
    app.rt.pointer_up(x, y);
    let film = app.film("bolt", 20);
    assert!(steps(&film, 1) > 3, "{film:?}");
}
