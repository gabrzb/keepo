mod access;
mod backups;
mod drafts;
mod entries;
mod motion;
mod pages;

use std::fs;
use std::time::{Duration, Instant};

use jiff::{SignedDuration, Timestamp};
use rune::{Env, Key, KeyEvent, Mods, Runtime, TextEdit};
use zeroize::Zeroizing;

use super::dialog::Dialog;
use super::state::{Page, Screen, State};
use super::{demo, screens, spec, view};
use crate::core::model::{Content, Item, Kind};
use crate::core::settings::{Order, Settings, Start, Theme};
use crate::core::testing::{LIGHT, OTHER, PASSWORD, TempDir};
use crate::core::vault::Vault;
use crate::core::vault::retention::Keep;

struct App {
    rt: Runtime<State>,
    dir: TempDir,
    clock: f64,
}

impl App {
    fn new() -> Self {
        let dir = TempDir::new();
        let state = State { settings_path: Some(dir.0.join("settings.json")), ..State::default() };
        let mut app = App { rt: Runtime::new(state, view, (1280.0, 760.0), Env::new(true, 1.0)), dir, clock: 0.0 };
        app.frame();
        app
    }

    fn open(items: Vec<(crate::core::model::Id, Item)>) -> Self {
        let mut app = App::new();
        let App { rt, dir, .. } = &mut app;
        rt.update(|s, _| demo::fill(s, dir, items));
        app.settle();
        app
    }

    fn state(&self) -> &State {
        &self.rt.state
    }

    fn frame(&mut self) {
        for _ in 0..3 {
            self.rt.frame(1.0);
        }
    }

    fn settle(&mut self) {
        let start = Instant::now();
        loop {
            self.poll();
            self.frame();
            let state = self.state();
            if state.jobs.running == 0 && state.view.opening.is_none() && !state.view.unlocking.covers_page() {
                return;
            }
            assert!(start.elapsed() < Duration::from_secs(30), "a job never finished");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    fn poll(&mut self) {
        let poll = spec().poll.unwrap();
        self.clock += 0.02;
        let clock = self.clock;
        self.rt.update(move |s, tx| {
            poll(s, clock, tx);
        });
    }

    fn unlock_until_it_turns(&mut self) {
        self.type_into("password", PASSWORD);
        self.press(Key::Enter);
        let start = Instant::now();
        while self.state().view.opening.is_none() {
            assert!(start.elapsed() < Duration::from_secs(30), "the vault never opened");
            self.poll();
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    fn film(&mut self, key: &str, frames: usize) -> Vec<[f32; 4]> {
        (0..frames)
            .filter_map(|_| {
                self.rt.frame(0.02);
                self.rt.presented(key).map(|shown| shown.0)
            })
            .collect()
    }

    fn click(&mut self, key: &str) {
        let (x, y) = self.rt.find(key).unwrap_or_else(|| panic!("no {key}"));
        self.rt.pointer_down(x, y);
        self.rt.pointer_up(x, y);
        self.frame();
    }

    fn press(&mut self, key: Key) {
        self.rt.key(KeyEvent { key, mods: Mods::default() });
        self.frame();
    }

    fn type_into(&mut self, key: &str, text: &str) {
        self.click(key);
        self.press(Key::Text(text.into()));
    }

    fn notice(&self) -> &str {
        self.state().view.notice.as_ref().map_or("", |notice| &notice.text)
    }
}

fn steps(film: &[[f32; 4]], side: usize) -> usize {
    let mut values: Vec<i32> = film.iter().map(|rect| (rect[side] * 4.0) as i32).collect();
    values.dedup();
    values.len()
}
