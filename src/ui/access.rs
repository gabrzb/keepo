use std::path::PathBuf;
use std::time::Duration;

use jiff::{SignedDuration, Timestamp};
use rune::{FileDialogOptions, Tx};
use zeroize::Zeroizing;

use super::editor::Editor;
use super::layout;
use super::session::Session;
use super::state::{Screen, State};
use super::unlocking::Unlocking;
use crate::core::model::{Id, Item};
use crate::core::vault::{EXTENSIONS, Error, Vault};
use crate::core::{crypto, keyfile};

const FREE_ATTEMPTS: u32 = 3;
const LONGEST_WAIT: u32 = 30;

fn wait(failures: u32) -> u32 {
    match failures.checked_sub(FREE_ATTEMPTS) {
        Some(extra) => (1 << extra.min(5)).min(LONGEST_WAIT),
        None => 0,
    }
}

fn vault_filter() -> Vec<(String, Vec<String>)> {
    vec![("Cofre do Keepo".into(), EXTENSIONS.map(Into::into).into())]
}

impl State {
    pub fn unlock(&mut self, tx: &mut Tx) {
        if self.view.busy || self.view.form.password.text.is_empty() || self.seconds_to_retry() > 0 {
            return;
        }
        let key_file = self.view.needs_key_file.then(|| self.key_file()).flatten();
        if self.view.needs_key_file && key_file.is_none() {
            return self.fail(Error::NeedsKeyFile.to_string());
        }
        let password = Zeroizing::new(self.view.form.password.text.clone());
        let (path, options) = (self.path.clone(), self.default_options());
        self.view.busy = true;
        self.view.notice = None;
        let visit = self.visit;
        self.run(
            move || {
                let open = || {
                    let key = key_file.as_deref().map(keyfile::read).transpose()?;
                    Session::load(Vault::open_with(&path, &password, key)?, options)
                };
                (open(), path, key_file)
            },
            move |state, (result, path, key_file), tx| {
                if state.visit != visit {
                    return;
                }
                state.view.busy = false;
                if result.is_ok() {
                    state.settings.remember(&path).key_file = key_file;
                }
                match result {
                    Ok(session) if state.still.get() => state.enter(session),
                    Ok(session) => {
                        state.view.busy = true;
                        state.view.opening = Some(session);
                        state.view.unlocking.open(state.typed());
                        tx.wake_after(Duration::ZERO);
                    }
                    Err(Error::Crypto(crypto::Error::Unopened)) => state.refuse(tx),
                    Err(e) => state.fail(e.to_string()),
                }
            },
        );
        tx.request_poll();
    }

    pub fn typed(&self) -> usize {
        self.view.form.password.text.chars().count()
    }

    pub fn turn_lock(&mut self, clock: f64, tx: &mut Tx) -> bool {
        let moving = self.view.unlocking.step(clock, self.typed(), self.still.get());
        if self.view.opening.is_some() && self.still.get() {
            return self.skip_unlocking(tx);
        }
        if self.view.unlocking.ready_to_enter()
            && let Some(session) = self.view.opening.take()
        {
            let film = std::mem::take(&mut self.view.unlocking);
            let name = std::mem::take(&mut self.view.form.name);
            self.enter(session);
            self.view.unlocking = film;
            // Still written on the door of a new vault while it swings.
            self.view.form.name = name;
        }
        if moving {
            tx.wake_after(Duration::ZERO);
        }
        moving
    }

    /// Lands on the vault at once. Tells whether there was anything to skip.
    pub fn skip_unlocking(&mut self, tx: &mut Tx) -> bool {
        if let Some(session) = self.view.opening.take() {
            self.enter(session);
        } else if self.session.is_some() && self.view.unlocking.covers_page() {
            self.view.unlocking = Unlocking::default();
        } else {
            return false;
        }
        tx.request_poll();
        true
    }

    fn refuse(&mut self, tx: &mut Tx) {
        tx.animated();
        self.failures += 1;
        self.view.login_failed = true;
        self.view.unlocking.refuse(self.typed());
        tx.wake_after(Duration::ZERO);
        self.view.form.password.clear();
        self.retry_at = Timestamp::now() + SignedDuration::from_secs(wait(self.failures).into());
        tx.focus("password", false);
    }

    pub fn seconds_to_retry(&self) -> i64 {
        let left = self.retry_at.duration_since(Timestamp::now());
        // A clock set back must not lock the user out for longer than the rule.
        (left.as_millis() as f64 / 1000.0).ceil().clamp(0.0, LONGEST_WAIT.into()) as i64
    }

    pub fn create(&mut self, tx: &mut Tx) {
        if self.view.busy {
            return;
        }
        let name = self.view.form.name.text.trim().replace(['/', '\0'], "-");
        if name.is_empty() {
            return self.fail("Dê um nome ao cofre");
        }
        if !crypto::is_strong_master(&self.view.form.new.text) {
            return self.fail(Error::WeakPassword.to_string());
        }
        if self.view.form.new.text != self.view.form.repeat.text {
            return self.fail("As duas senhas não são iguais");
        }
        if let Some(folder) = &self.app_folder {
            return self.create_at(folder.join(format!("{name}.keepo")));
        }
        let documents = std::env::home_dir().map(|home| {
            let documents = home.join("Documentos");
            if documents.is_dir() { documents } else { home }
        });
        let options = FileDialogOptions {
            title: "Onde guardar o cofre".into(),
            directory: documents,
            file_name: Some(format!("{name}.keepo")),
            filters: vault_filter(),
            ..Default::default()
        };
        tx.save_file(options, |state: &mut State, result, _| {
            if let Some(path) = state.picked(result) {
                state.create_at(path);
            }
        });
    }

    pub fn create_at(&mut self, mut path: PathBuf) {
        if !EXTENSIONS.iter().any(|known| path.extension().is_some_and(|extension| extension == *known)) {
            path.as_mut_os_string().push(".keepo");
        }
        let password = Zeroizing::new(self.view.form.new.text.clone());
        let (target, options) = (path.clone(), self.default_options());
        self.view.busy = true;
        self.view.notice = None;
        let visit = self.visit;
        self.run(
            move || Session::load(Vault::create(&target, &password)?, options),
            move |state, result, tx| {
                if state.visit != visit {
                    if result.is_ok() {
                        state.settings.remember(&path);
                        state.save_settings();
                        state.tell("Cofre criado. Abra com a senha que você escolheu");
                    }
                    return;
                }
                state.view.busy = false;
                match result {
                    Ok(session) => {
                        state.path = path;
                        if state.still.get() || layout::compact() {
                            state.enter(session);
                            tx.animated();
                            return;
                        }
                        // The vault exists already, even if the film of the door is cut short.
                        state.settings.remember(&state.path);
                        state.save_settings();
                        state.view.busy = true;
                        state.view.opening = Some(session);
                        state.view.unlocking.create(state.view.form.new.text.chars().count());
                        tx.wake_after(Duration::ZERO);
                    }
                    Err(Error::File(e)) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                        state.fail("Já existe um arquivo com esse nome. Escolha outro");
                    }
                    Err(e) => state.fail(e.to_string()),
                }
            },
        );
    }

    pub fn find_vault(&mut self, tx: &mut Tx) {
        if let Some(folder) = self.app_folder.clone() {
            return self.pick_vault(folder, tx);
        }
        let options = FileDialogOptions { title: "Buscar cofre".into(), filters: vault_filter(), ..Default::default() };
        tx.open_file(options, |state: &mut State, result, tx| {
            if let Some(path) = state.picked(result) {
                state.choose_vault(&path, tx);
            }
        });
    }

    pub fn lock(&mut self, tx: &mut Tx) {
        let unsaved = self.keep_draft().err();
        if unsaved.is_some() {
            self.seal_draft();
        }
        self.back_up_on_close();
        self.close_session(tx);
        if let Some(e) = unsaved {
            self.fail(format!("O rascunho ainda não foi salvo. Abra o cofre antes de fechar o Keepo. {e}"));
        }
    }

    pub fn computer_locked(&mut self, tx: &mut Tx) {
        if self.session.is_some() {
            self.lock(tx);
            self.view.unlocking = Unlocking::default();
        } else if self.view.busy {
            self.show(if self.screen == Screen::Create { Screen::Vaults } else { self.screen });
        }
    }

    /// Wayland does not tell a minimized window from one on another desktop: both lock.
    pub fn minimized(&mut self, tx: &mut Tx) {
        // The file picker of Android covers the app, which is not the user leaving it.
        if self.picking && self.app_folder.is_some() {
            return;
        }
        if self.settings.lock_on_minimize && (self.session.is_some() || self.view.busy) {
            self.computer_locked(tx);
            self.tell_after(if self.app_folder.is_some() {
                "Cofre bloqueado ao sair do app"
            } else {
                "Cofre bloqueado ao minimizar"
            });
        }
    }

    /// Unsaved work becomes a separate entry, so a half-typed password never replaces a good one.
    pub fn keep_draft(&mut self) -> Result<(), Error> {
        let Some(session) = self.session.as_mut().filter(|_| self.editor.is_dirty()) else { return Ok(()) };
        let (id, draft) = self.editor.draft()?;
        match session.apply(vec![(id, draft.clone())], &[]) {
            Err(Error::ChangedOutside) => {
                session.vault().add_to_changed_file(id, &draft)?;
                session.changed = true;
                Ok(())
            }
            other => other,
        }
    }

    /// shortcut: changing the password elsewhere makes it unreadable, store it on disk if that ever happens.
    fn seal_draft(&mut self) {
        let Some(session) = &self.session else { return };
        let sealed = self.editor.draft().map_err(Error::from).and_then(|(id, draft)| {
            let data = session.vault().seal_item(&id, &draft)?;
            Ok((id, data))
        });
        self.sealed_drafts.extend(sealed);
    }

    pub fn recover_drafts(&mut self) {
        let Some(session) = &self.session else { return };
        let vault = session.vault();
        let found: Vec<(Id, Item)> =
            self.sealed_drafts.iter().filter_map(|(id, data)| Some((*id, vault.open_item(id, data)?))).collect();
        drop(vault);
        let ids: Vec<Id> = found.iter().map(|(id, _)| *id).collect();
        if !found.is_empty() && self.apply(found, &[]) {
            self.sealed_drafts.retain(|(id, _)| !ids.contains(id));
            self.tell("Rascunho recuperado. Está na lista, com (rascunho) no nome");
        }
    }

    pub fn close_session(&mut self, tx: &mut Tx) {
        self.remember_page();
        self.session = None;
        self.editor = Editor::default();
        tx.clear_secret_clipboard();
        self.show(Screen::Login);
        if !self.still.get() {
            self.view.unlocking = Unlocking::closing();
            tx.wake_after(Duration::ZERO);
        }
        tx.focus_when_shown("password", false);
    }

    pub fn touch(&mut self) {
        self.last_activity = Timestamp::now();
    }

    fn idle_deadline(&self) -> Option<Timestamp> {
        let minutes = self.settings.lock_after_minutes?;
        Some(self.last_activity + SignedDuration::from_mins(minutes.into()))
    }

    fn hide_when_due(&mut self, now: Timestamp, tx: &mut Tx) -> bool {
        let (Some(session), Some(seconds)) = (&mut self.session, self.settings.hide_shown_after_seconds) else {
            return false;
        };
        let password =
            session.open.and_then(|id| session.entry(&id)).is_some_and(|entry| entry.content.kind().has_password());
        if !session.shown || !password {
            return false;
        }
        let due = session.shown_at + SignedDuration::from_secs(seconds as i64);
        if now < due {
            tx.wake_at_unix(due.as_millisecond() + 1);
            return false;
        }
        session.shown = false;
        tx.animated();
        true
    }

    /// Wall clock on purpose: time asleep counts as idle.
    pub fn tick(&mut self, tx: &mut Tx) -> bool {
        let now = Timestamp::now();
        let mut changed = false;
        if self.session.is_some() {
            if now < self.last_activity {
                self.last_activity = now;
            }
            if self.idle_deadline().is_some_and(|deadline| now >= deadline) {
                self.lock(tx);
                self.tell_after("Cofre bloqueado por falta de uso");
                return true;
            }
            changed |= self.hide_when_due(now, tx);
            changed |= self.back_up_when_due(now);
            let second = now + SignedDuration::from_secs(1);
            let next = self.session.as_ref().map_or(now, |session| session.next_backup_check).max(second);
            let counting = self.session.as_ref().is_some_and(|session| {
                session.open.and_then(|id| session.entry(&id)).is_some_and(|entry| entry.content.totp().is_some())
            });
            let next = if counting { second } else { next };
            changed |= counting;
            tx.wake_at_unix(self.idle_deadline().map_or(next, |deadline| deadline.min(next)).as_millisecond());
        }
        if self.screen == Screen::Login && self.seconds_to_retry() > 0 {
            tx.wake_after(Duration::from_millis(250));
            changed = true;
        }
        changed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_wait_grows_only_after_a_few_mistakes_and_has_a_ceiling() {
        let waits: Vec<_> = (0..10).map(wait).collect();
        assert_eq!(waits, [0, 0, 0, 1, 2, 4, 8, 16, 30, 30]);
        assert_eq!(wait(u32::MAX), 30);
    }
}
