use super::*;

#[test]
fn backup_only_runs_on_its_own_after_the_user_turns_it_on() {
    let mut app = App::open(demo::items());
    let folder = app.dir.0.join("backups");
    fs::create_dir(&folder).unwrap();
    let count = |folder: &std::path::Path| fs::read_dir(folder).unwrap().count();

    let chosen = folder.clone();
    app.rt.update(move |s, _| {
        s.settings.remember(&s.path.clone()).backup_folder = Some(chosen);
        s.session.as_mut().unwrap().changed = true;
        s.refresh_backups();
    });
    app.settle();
    app.settle();
    app.rt.update(|s, tx| assert!(s.request_quit(tx)));
    app.settle();
    assert_eq!(count(&folder), 0);

    app.rt.update(|s, _| s.quitting = false);
    app.type_into("password", PASSWORD);
    app.press(Key::Enter);
    app.settle();
    app.rt.update(|s, tx| s.go(Screen::Page(Page::Backup), tx));
    app.settle();
    app.click("backup");
    app.settle();
    assert_eq!(count(&folder), 1);

    app.click("automatic");
    assert!(app.state().automatic_backup());
    let saved = Settings::load(&app.dir.0.join("settings.json")).unwrap();
    assert!(saved.vaults[0].automatic_backup);
    app.settle();
    app.click("backup-hour-less");
    app.click("backup-keep-1 mês");
    let saved = Settings::load(&app.dir.0.join("settings.json")).unwrap();
    assert_eq!((saved.vaults[0].backup_hour, saved.vaults[0].backup_keep), (8, Keep::Month));
    app.settle();
    let before = count(&folder);
    std::thread::sleep(Duration::from_millis(1100));
    app.rt.update(|s, tx| {
        s.session.as_mut().unwrap().changed = true;
        assert!(!s.request_quit(tx), "quitting waits for the backup");
    });
    app.settle();
    assert_eq!(count(&folder), before + 1);
}

#[test]
fn a_change_made_during_a_backup_is_backed_up_on_close() {
    let mut app = App::open(demo::items());
    let folder = app.dir.0.join("backups");
    fs::create_dir(&folder).unwrap();
    let chosen = folder.clone();
    app.rt.update(move |s, _| {
        let known = s.settings.remember(&s.path.clone());
        (known.backup_folder, known.automatic_backup) = (Some(chosen), true);
        s.back_up(false);
        let running = s.jobs.running;
        assert!(s.back_up_on_close());
        assert_eq!(s.jobs.running, running, "nothing changed since the backup began");
        std::thread::sleep(Duration::from_millis(1100));
        assert!(s.trash_entry([3; 16]));
        assert!(s.back_up_on_close());
        assert_eq!(s.jobs.running, running + 1);
    });
    app.settle();
    assert_eq!(fs::read_dir(&folder).unwrap().count(), 2);
}

#[test]
fn a_failed_backup_is_reported_and_does_not_trap_the_user() {
    let mut app = App::open(demo::items());
    let missing = app.dir.0.join("unplugged");
    app.rt.update(move |s, tx| {
        let known = s.settings.remember(&s.path.clone());
        known.backup_folder = Some(missing);
        known.automatic_backup = true;
        s.session.as_mut().unwrap().changed = true;
        assert!(!s.request_quit(tx));
    });
    app.settle();
    assert!(app.notice().contains("não foi gravado"), "{}", app.notice());
    app.rt.update(|s, tx| assert!(s.request_quit(tx)));
}

#[test]
fn a_shutdown_waits_for_the_last_backup() {
    let mut app = App::open(demo::items());
    let folder = app.dir.0.join("backups");
    fs::create_dir(&folder).unwrap();
    let chosen = folder.clone();
    app.rt.update(move |s, tx| {
        let known = s.settings.remember(&s.path.clone());
        known.backup_folder = Some(chosen);
        known.automatic_backup = true;
        s.session.as_mut().unwrap().changed = true;
        assert!(!s.request_quit(tx));
        s.wait_for_jobs(Duration::from_secs(10), tx);
    });
    assert_eq!(fs::read_dir(&folder).unwrap().count(), 1);
}

#[test]
fn a_running_backup_fills_its_line() {
    let mut app = App::open(demo::items());
    let folder = app.dir.0.join("backups");
    fs::create_dir(&folder).unwrap();
    app.rt.update(move |s, tx| {
        s.settings.remember(&s.path.clone()).backup_folder = Some(folder);
        s.go(Screen::Page(Page::Backup), tx);
    });
    app.settle();
    let (x, y) = app.rt.find("backup").unwrap();
    app.rt.pointer_down(x, y);
    app.rt.pointer_up(x, y);
    app.rt.frame(0.02);
    let poll = spec().poll.unwrap();
    while app.state().jobs.running > 0 {
        app.rt.update(move |s, tx| {
            poll(s, 0.0, tx);
        });
    }
    let film = app.film("filled", 30);
    assert!(steps(&film, 2) > 3, "{film:?}");
    assert_eq!(app.state().session.as_ref().unwrap().backup_shown, 16);
}

#[test]
fn choosing_a_copy_moves_its_restore_button() {
    use crate::core::vault::backup::{Backup, State as Copy};
    let mut app = App::open(demo::items());
    let folder = app.dir.0.clone();
    let taken = |hours: i64| Timestamp::from_second(1_790_000_000).unwrap() - SignedDuration::from_hours(hours);
    app.rt.update(move |s, tx| {
        s.settings.remember(&s.path.clone()).backup_folder = Some(folder);
        s.go(Screen::Page(Page::Backup), tx);
        let copy = |hours: i64| Backup { path: "x".into(), taken: taken(hours), state: Copy::Intact { entries: 1 } };
        s.session.as_mut().unwrap().backups = Some(vec![copy(48), copy(0), copy(24)]);
    });
    app.frame();
    let row = |hours: i64, part: &str| format!("backup-{}{part}", taken(hours).as_second());
    assert!(app.rt.find(&row(0, "/restore")).is_some(), "the newest copy is in front");
    app.click(&row(24, ""));
    assert!(app.rt.find(&row(24, "/restore")).is_some() && app.rt.find(&row(0, "/restore")).is_none());
    assert!(app.rt.find(&row(0, "")).unwrap().1 < app.rt.find(&row(24, "")).unwrap().1);
}
