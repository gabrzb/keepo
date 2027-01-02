//! An open vault, and what the pages remember about it until it locks.

use std::cell::Cell;
use std::collections::{HashMap, HashSet};
use std::sync::atomic::AtomicUsize;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use jiff::Timestamp;
use rune::Tx;
use zeroize::Zeroizing;

use super::format;
use crate::core::crypto;
use crate::core::generator::Options;
use crate::core::health::{self, Problem, Strength};
use crate::core::model::{Entry, Id, Item, Kind};
use crate::core::vault::backup::Backup;
use crate::core::vault::{Error, Vault};

const KEPT_PASSWORDS: usize = 8;
pub const BACKUP_CELLS: usize = 16;

pub struct Session {
    pub vault: Arc<Mutex<Vault>>,
    pub items: Vec<(Id, Item)>,
    strength: Strength,
    pub problems: HashMap<Id, Problem>,
    warn_old: bool,
    pub open: Option<Id>,
    pub shown: bool,
    pub shown_at: Timestamp,
    pub hovered_line: Option<usize>,
    pub collapsed: HashSet<Option<Id>>,
    pub stretched: Option<Option<Id>>,
    pub drawn_flat: Cell<bool>,
    pub selected: Option<HashSet<Id>>,
    pub used: Vec<(Id, Timestamp)>,
    pub options: Options,
    pub generated: Zeroizing<String>,
    pub previous: Vec<(Zeroizing<String>, Timestamp)>,
    pub backups: Option<Vec<Backup>>,
    /// The copy whose buttons show, or the newest one.
    pub backup_open: Option<Timestamp>,
    pub backing_up: bool,
    pub backup_run: usize,
    pub backup_shown: usize,
    pub backup_cells: Arc<AtomicUsize>,
    pub trimming: bool,
    /// How far the hand holding the generator dial is from the length it set, in radians.
    pub dial: f32,
    pub changed: bool,
    pub has_key_file: bool,
    pub next_backup_check: Timestamp,
}

impl Session {
    pub fn load(vault: Vault, options: Options) -> Result<Self, Error> {
        let items = vault.items()?;
        let strength = health::strength(&items);
        Ok(Session {
            problems: HashMap::new(),
            warn_old: false,
            strength,
            has_key_file: vault.key_file().is_some(),
            items,
            vault: Arc::new(Mutex::new(vault)),
            open: None,
            shown: false,
            shown_at: Timestamp::UNIX_EPOCH,
            hovered_line: None,
            collapsed: HashSet::new(),
            stretched: None,
            drawn_flat: Cell::new(false),
            selected: None,
            used: Vec::new(),
            options,
            generated: Zeroizing::default(),
            previous: Vec::new(),
            backups: None,
            backup_open: None,
            backing_up: false,
            backup_run: 0,
            backup_shown: BACKUP_CELLS,
            backup_cells: Arc::default(),
            trimming: false,
            dial: 0.0,
            changed: false,
            next_backup_check: Timestamp::UNIX_EPOCH,
        })
    }

    pub fn vault(&self) -> MutexGuard<'_, Vault> {
        locked(&self.vault)
    }

    pub fn apply(&mut self, save: Vec<(Id, Item)>, delete: &[Id]) -> Result<(), Error> {
        self.vault().apply(&save, delete)?;
        self.changed = true;
        for id in delete {
            self.strength.remove(id);
        }
        self.items.retain(|(id, _)| !delete.contains(id));
        let places: HashMap<Id, usize> = self.items.iter().zip(0..).map(|((id, _), at)| (*id, at)).collect();
        let secret = |item| health::password(item).map(|(_, password)| password);
        let changed = save.iter().filter(|(id, item)| match places.get(id) {
            Some(at) => secret(item) != secret(&self.items[*at].1),
            None => !self.strength.contains_key(id),
        });
        let strength = health::strength(changed);
        self.strength.extend(strength);
        for (id, item) in save {
            match places.get(&id) {
                Some(at) => self.items[*at].1 = item,
                None => self.items.push((id, item)),
            }
        }
        let live: HashSet<Id> = self.entries().map(|(id, _)| *id).collect();
        self.used.retain(|(id, _)| live.contains(id));
        if self.open.is_some_and(|id| !live.contains(&id)) {
            self.close_entry();
        }
        self.rate(self.warn_old);
        Ok(())
    }

    /// Takes the strength of items about to be saved, which were rated off the UI thread.
    pub fn already_rated(&mut self, strength: Strength) {
        self.strength.extend(strength);
    }

    pub fn rate(&mut self, warn_old: bool) {
        self.warn_old = warn_old;
        let now = warn_old.then(|| Timestamp::now().as_second());
        self.problems = health::problems(&self.items, &self.strength, now);
    }

    pub fn keep_generated(&mut self, new: Zeroizing<String>) {
        let old = std::mem::replace(&mut self.generated, new);
        if !old.is_empty() {
            self.previous.insert(0, (old, Timestamp::now()));
            self.previous.truncate(KEPT_PASSWORDS);
        }
    }

    pub fn close_entry(&mut self) {
        self.open = None;
        self.shown = false;
    }

    pub fn stretch(&mut self, tx: &mut Tx) -> bool {
        if self.stretched.is_none() {
            return false;
        }
        if !self.drawn_flat.take() {
            tx.wake_after(Duration::from_millis(1));
            return false;
        }
        self.stretched = None;
        tx.animated();
        true
    }

    pub fn shelf(&self, entry: &Entry) -> Option<Id> {
        entry
            .folder
            .filter(|folder| self.items.iter().any(|(id, item)| id == folder && matches!(item, Item::Folder { .. })))
    }

    pub fn open_entry(&mut self, id: Id, shown: bool) {
        self.open = Some(id);
        self.shown = shown;
        if shown {
            self.shown_at = Timestamp::now();
            self.mark_used(id);
        }
    }

    pub fn mark_used(&mut self, id: Id) {
        self.used.retain(|(known, _)| *known != id);
        self.used.insert(0, (id, Timestamp::now()));
    }

    pub fn entry(&self, id: &Id) -> Option<&Entry> {
        self.items.iter().find_map(|(known, item)| match item {
            Item::Entry(entry) if known == id => Some(entry),
            _ => None,
        })
    }

    pub fn entries(&self) -> impl Iterator<Item = (&Id, &Entry)> {
        self.items.iter().filter_map(|(id, item)| match item {
            Item::Entry(entry) if entry.deleted.is_none() => Some((id, entry)),
            _ => None,
        })
    }

    pub fn trash(&self) -> Vec<(Id, &Entry)> {
        let mut all: Vec<_> = self
            .items
            .iter()
            .filter_map(|(id, item)| match item {
                Item::Entry(entry) if entry.deleted.is_some() => Some((*id, entry)),
                _ => None,
            })
            .collect();
        all.sort_by_key(|(id, entry)| (std::cmp::Reverse(entry.deleted), *id));
        all
    }

    pub fn folders(&self, wanted: Kind) -> impl Iterator<Item = (&Id, &str)> {
        self.items.iter().filter_map(move |(id, item)| match item {
            Item::Folder { name, kind } if *kind == wanted => Some((id, name.as_str())),
            _ => None,
        })
    }

    /// Sorted by name.
    pub fn folder_choices(&self, wanted: Kind) -> Vec<(Option<Id>, String)> {
        let mut folders: Vec<_> = self.folders(wanted).map(|(id, name)| (Some(*id), name.to_string())).collect();
        folders.sort_by_cached_key(|(_, name)| format::fold(name));
        folders
    }

    pub fn total(&self, kind: Option<Kind>) -> usize {
        self.entries().filter(|(_, entry)| kind.is_none_or(|kind| entry.content.kind() == kind)).count()
    }

    pub fn moved(&self, ids: &HashSet<Id>, folder: Option<Id>) -> Vec<(Id, Item)> {
        self.entries()
            .filter(|(id, entry)| ids.contains(*id) && entry.folder != folder)
            .map(|(id, entry)| (*id, Item::Entry(Entry { folder, ..entry.clone() })))
            .collect()
    }
}

/// A panic in another job leaves the vault usable: each write is a transaction.
pub fn locked(vault: &Mutex<Vault>) -> MutexGuard<'_, Vault> {
    vault.lock().unwrap_or_else(PoisonError::into_inner)
}

pub fn fresh_id() -> Result<Id, crypto::Error> {
    crypto::random_bytes()
}
