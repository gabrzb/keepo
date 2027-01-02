use super::*;

#[test]
fn every_page_draws_with_an_empty_and_a_full_vault() {
    for items in [Vec::new(), demo::items()] {
        let mut app = App::open(items);
        for page in [
            Page::Home,
            Page::All,
            Page::Kind(Kind::Password),
            Page::Kind(Kind::Note),
            Page::Kind(Kind::Wifi),
            Page::Generator,
            Page::Backup,
            Page::Security,
            Page::Preferences,
        ] {
            app.rt.update(move |s, tx| s.go(Screen::Page(page), tx));
            app.frame();
            assert_eq!(app.state().screen, Screen::Page(page));
            assert!(app.rt.find("sidebar").is_some());
        }
    }
}

#[test]
fn the_accessibility_tree_never_holds_a_secret() {
    let mut app = App::open(demo::items());
    app.rt.update(|s, tx| {
        s.go(Screen::Page(Page::All), tx);
        s.session.as_mut().unwrap().open_entry([3; 16], true);
    });
    app.frame();
    let tree = format!("{:?}", app.rt.accessibility_tree());
    assert!(tree.contains("Banco Inter"));
    assert!(!tree.contains("tR7#kQ2v"));
}

#[test]
fn a_large_vault_only_builds_the_visible_rows() {
    let items = (0..2000_u32).map(|n| {
        let mut id = [0; 16];
        id[..4].copy_from_slice(&n.to_le_bytes());
        let mut item = crate::core::testing::login(&format!("Site {n}"), "x");
        if let Item::Entry(entry) = &mut item {
            entry.content = Content::Note { text: Zeroizing::new("texto".into()) };
        }
        (id, item)
    });
    let mut app = App::open(items.collect());
    app.rt.update(|s, tx| s.go(Screen::Page(Page::All), tx));
    let start = Instant::now();
    app.frame();
    assert!(app.rt.elements().len() < 2000, "{}", app.rt.elements().len());
    assert!(start.elapsed() < Duration::from_secs(5));
}

#[test]
fn many_warnings_and_a_full_trash_only_build_the_visible_rows() {
    let items = (0..1000_u32).map(|n| {
        let mut id = [0; 16];
        id[..4].copy_from_slice(&n.to_le_bytes());
        (id, crate::core::testing::login(&format!("Site {n}"), &format!("abc{n}")))
    });
    let mut app = App::open(items.collect());
    assert_eq!(app.state().session.as_ref().unwrap().problems.len(), 1000);
    app.click("page-Segurança");
    assert!(app.rt.elements().len() < 1000, "{}", app.rt.elements().len());

    app.rt.update(|s, _| {
        let deleted = s.session.as_ref().unwrap().items.iter().map(|(id, item)| {
            let Item::Entry(entry) = item else { unreachable!() };
            (
                *id,
                Item::Entry(crate::core::model::Entry { deleted: Some(Timestamp::now().as_second()), ..entry.clone() }),
            )
        });
        let deleted = deleted.collect();
        assert!(s.apply(deleted, &[]));
    });
    app.click("page-Lixeira");
    assert!(app.rt.find("empty-trash").is_some());
    assert!(app.rt.elements().len() < 1000, "{}", app.rt.elements().len());
}

#[test]
fn larger_text_grows_only_as_far_as_the_window_allows() {
    for (size, text, zoom) in
        [((1100.0, 660.0), 20, 1.0), ((1920.0, 1080.0), 20, 20.0 / 14.0), ((1920.0, 1080.0), 12, 12.0 / 14.0)]
    {
        let dir = TempDir::new();
        let mut state = State::default();
        state.settings.text_size = text;
        demo::fill(&mut state, &dir, demo::items());
        let mut rt = Runtime::new(state, view, size, Env::new(true, 1.0));
        for frame in 0..4 {
            rt.frame(f64::from(frame));
            assert!((rt.zoom() - zoom).abs() < 0.001, "{size:?} {text}: {} on frame {frame}", rt.zoom());
        }
    }
}

#[test]
fn the_whole_page_is_reachable_with_the_keyboard() {
    let mut app = App::open(demo::items());
    app.rt.update(|s, tx| s.go(Screen::Page(Page::All), tx));
    app.frame();
    let mut seen = std::collections::HashSet::new();
    for _ in 0..80 {
        app.press(Key::Tab);
        seen.extend(app.rt.elements().into_iter().filter(|e| e.focused).filter_map(|e| e.key));
    }
    for key in ["page-Geral", "page-Backup", "lock", "search", "new", "name-pin", "copy"] {
        assert!(seen.contains(key), "{key} is not reachable: {seen:?}");
    }
}

#[test]
fn the_length_of_a_password_only_shows_when_asked() {
    let mut state = State::default();
    assert_eq!(state.teeth("curta"), state.teeth("uma senha bem mais longa"));
    state.settings.show_real_length = true;
    assert_eq!(state.teeth("curta"), 5);
}

#[test]
fn turning_the_dial_changes_the_length_and_keeps_one_password() {
    use crate::core::generator::{MAX_LENGTH, MAX_WORDS, MIN_LENGTH};
    for (text_size, by_words) in [(14, false), (20, false), (14, true)] {
        let mut app = App::open(Vec::new());
        app.rt.update(move |s, tx| {
            s.settings.text_size = text_size;
            s.session.as_mut().unwrap().options.by_words = by_words;
            s.go(Screen::Page(Page::Generator), tx);
            s.generate();
        });
        app.frame();
        let size = |app: &App| {
            let options = app.state().session.as_ref().unwrap().options;
            if by_words { options.words } else { options.length }
        };
        let dial = crate::ui::components::Dial::on_page();
        let left = app.rt.presented("machine").unwrap().0[0];
        // Drags the scale by its rim, in degrees, and tells how many passwords that kept.
        let mut turn = |from: i32, to: i32| {
            let at = |degree: i32| {
                let [x, y] = dial.on_scale((degree as f32).to_radians());
                (left + x, y)
            };
            let kept = |app: &App| app.state().session.as_ref().unwrap().previous.len();
            let before = kept(&app);
            app.rt.pointer_down(at(from).0, at(from).1);
            for k in 1..=20 {
                let (x, y) = at(from + (to - from) * k / 20);
                app.rt.pointer_move(x, y);
                app.frame();
            }
            app.rt.pointer_up(at(to).0, at(to).1);
            app.frame();
            let session = app.state().session.as_ref().unwrap();
            assert!(!session.trimming && session.dial == 0.0);
            (size(&app), kept(&app) - before)
        };
        if by_words {
            assert_eq!(turn(20, -20).0, MAX_WORDS);
            continue;
        }
        assert_eq!(turn(10, -10), (28, 1), "the scale follows the hand to the left");
        assert_eq!(turn(-10, 10), (18, 1));
        assert_eq!(turn(-20, 20).0, MIN_LENGTH);
        assert_eq!(turn(0, -6).0, MIN_LENGTH + 3, "no slack after the stop");
        for _ in 0..3 {
            turn(20, -20);
        }
        assert_eq!(turn(20, -20).0, MAX_LENGTH);
    }
}

#[test]
fn skipping_lookalikes_is_kept_and_reaches_the_generator() {
    let mut app = App::open(Vec::new());
    app.click("page-Preferências");
    app.click("new-lookalikes");
    assert!(Settings::load(&app.dir.0.join("settings.json")).unwrap().password_skip_lookalikes);
    assert!(app.state().session.as_ref().unwrap().options.skip_lookalikes);
}

#[test]
fn a_repeated_password_hangs_from_one_key_and_each_warning_is_ignored_alone() {
    let mut app = App::open(demo::items());
    app.click("page-Segurança");
    let place =
        |app: &App, n: u8| app.rt.find(&format!("warning-{}/ignore", crate::ui::format::hex(&[n; 16]))).unwrap().1;
    let pitch = place(&app, 5) - place(&app, 4);
    assert_eq!(pitch, 68.0, "Correios right under Academia, on the same key");
    assert!(place(&app, 7) - place(&app, 5) > pitch, "another password, another key");
    app.click(&format!("warning-{}/ignore", crate::ui::format::hex(&[5; 16])));
    let session = app.state().session.as_ref().unwrap();
    assert!(session.entry(&[5; 16]).unwrap().ignored);
    assert!(!session.entry(&[4; 16]).unwrap().ignored);
}

#[test]
fn the_theme_follows_the_choice_and_the_system() {
    let mut app = App::open(Vec::new());
    let mut identity = |choice| {
        app.rt.update(move |s, _| s.settings.theme = choice);
        app.frame();
        crate::ui::theme::surface_identity()
    };
    let (contrast, light, dark) = (identity(Theme::Contrast), identity(Theme::Light), identity(Theme::Dark));
    assert!(contrast != light && light != dark && contrast != dark);
    assert!(identity(Theme::System) == dark);
}

#[test]
fn on_a_phone_every_control_fits_and_back_leads_home() {
    for width in [360.0, 411.0] {
        let dir = TempDir::new();
        let mut state = State::default();
        demo::fill(&mut state, &dir, demo::items());
        let mut app = App { rt: Runtime::new(state, view, (width, 800.0), Env::new(true, 1.0)), dir, clock: 0.0 };
        app.settle();
        for page in [
            Page::Home,
            Page::All,
            Page::Kind(Kind::Password),
            Page::Kind(Kind::Note),
            Page::Generator,
            Page::Backup,
            Page::Security,
            Page::Trash,
            Page::Preferences,
        ] {
            app.rt.update(move |s, tx| s.go(Screen::Page(page), tx));
            app.frame();
            assert!(app.rt.find("sidebar").is_none());
            let shown = app.rt.elements();
            assert!(shown.iter().any(|shown| shown.role == "button"));
            for shown in shown {
                if matches!(shown.role, "button" | "textbox" | "switch") {
                    let [x, _, w, _] = shown.rect;
                    assert!(x >= 0.0 && x + w <= width, "{page:?} {width}: {}", shown.path);
                }
            }
        }

        app.rt.update(|s, tx| s.go(Screen::Page(Page::Security), tx));
        app.frame();
        app.click(&format!("warning-{}", crate::ui::format::hex(&[7; 16])));
        app.click("ignore");
        assert!(app.state().session.as_ref().unwrap().entry(&[7; 16]).unwrap().ignored);
        app.rt.update(|s, tx| s.go(Screen::Page(Page::Preferences), tx));
        app.rt.update(|s, _| s.view.security_settings = true);
        app.frame();
        for shown in app.rt.elements() {
            if matches!(shown.role, "button" | "radio" | "switch") {
                let [x, _, w, _] = shown.rect;
                assert!(x >= 0.0 && x + w <= width, "security settings {width}: {}", shown.path);
            }
        }
        app.click("menu");
        app.click("page-Senhas");
        assert!(!app.state().view.menu);
        let id = app.state().session.as_ref().unwrap().items[0].0;
        app.rt.update(move |s, _| s.session.as_mut().unwrap().open_entry(id, false));
        app.frame();
        assert!(app.rt.find("menu").is_none() && app.rt.find("new").is_none());
        app.rt.update(|s, tx| assert!(s.back(tx)));
        assert!(app.state().session.as_ref().unwrap().open.is_none());
        assert_eq!(app.state().screen, Screen::Page(Page::Kind(Kind::Password)));
        app.rt.update(|s, tx| assert!(s.back(tx)));
        assert_eq!(app.state().screen, Screen::Page(Page::Home));
    }
}

#[test]
fn on_a_phone_nothing_covers_a_name_or_a_button() {
    let mut state = State::default();
    let dir = TempDir::new();
    demo::fill(&mut state, &dir, demo::items());
    let mut app = App { rt: Runtime::new(state, view, (390.0, 844.0), Env::new(true, 1.0)), dir, clock: 0.0 };
    app.settle();
    let rect =
        |app: &App, key: &str| app.rt.elements().into_iter().find(|e| e.key.as_deref() == Some(key)).unwrap().rect;

    app.rt.update(|s, tx| {
        s.go(Screen::Page(Page::All), tx);
        let session = s.session.as_mut().unwrap();
        session.open_entry(session.items[0].0, false);
        s.copy_secret("x".into(), "Senha copiada", tx);
    });
    app.frame();
    let [_, y, _, h] = rect(&app, "notice");
    assert!(y + h <= rect(&app, "opened-delete")[1]);

    // What the keyboard leaves of the page.
    app.rt.update(|s, tx| s.computer_locked(tx));
    app.rt.set_viewport((411.0, 520.0), 1.0);
    app.frame();
    let [_, y, _, h] = rect(&app, "login-vault");
    assert!(y + h <= crate::ui::components::LoginLock::new(411.0, 520.0, 200.0).ceiling, "{y} {h}");
}

#[test]
fn pages_worth_explaining_open_what_there_is_to_know() {
    for size in [(1280.0, 760.0), (390.0, 844.0)] {
        for items in [Vec::new(), demo::items()] {
            let dir = TempDir::new();
            let mut state = State::default();
            demo::fill(&mut state, &dir, items);
            let mut app = App { rt: Runtime::new(state, view, size, Env::new(true, 1.0)), dir, clock: 0.0 };
            app.settle();
            for page in [Page::Home, Page::Generator, Page::Backup, Page::Security, Page::Trash] {
                app.rt.update(move |s, tx| s.go(Screen::Page(page), tx));
                app.frame();
                app.click("info");
                assert!(matches!(app.state().view.dialog, Some(Dialog::Info)), "{page:?} {size:?}");
                app.click("dialog-cancel");
                assert!(app.state().view.dialog.is_none());
            }
            for page in [Page::All, Page::Kind(Kind::Password), Page::Preferences] {
                app.rt.update(move |s, tx| s.go(Screen::Page(page), tx));
                app.frame();
                assert!(app.rt.find("info").is_none(), "{page:?} {size:?}");
            }
        }
    }
}
