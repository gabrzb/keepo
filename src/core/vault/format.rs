//! What is inside the file of a vault.

use std::path::Path;

use rusqlite::config::DbConfig;
use rusqlite::{Connection, OpenFlags, Transaction, params};
use sha2::{Digest, Sha256};

use super::Error;
use crate::core::crypto::{self, Cost, Key, SALT_LEN};
use crate::core::model::{Id, Item};

/// Kept from the old name, like the "lacre/1" contexts: existing vaults depend on them.
pub(super) const APPLICATION_ID: i32 = 0x4C61_6372;
/// Formats 1 and 2 had no manifest. Such a vault is upgraded the first time it opens.
pub(super) const OLD_FORMAT: i32 = 1;
pub(super) const OLD_FORMAT_WITH_KEY_FILE: i32 = 2;
pub(super) const FORMAT: i32 = 3;
pub(super) const FORMAT_WITH_KEY_FILE: i32 = 4;

pub(super) fn connect(path: &Path) -> Result<Connection, Error> {
    let connection =
        Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX)?;
    // A trigger planted in the file could undo or change what is being saved.
    connection.set_db_config(DbConfig::SQLITE_DBCONFIG_ENABLE_TRIGGER, false)?;
    // No WAL: synced folders need the vault in a single file.
    connection.execute_batch("PRAGMA trusted_schema = OFF; PRAGMA secure_delete = ON; PRAGMA synchronous = EXTRA;")?;
    Ok(connection)
}

pub(super) fn connect_read_only(path: &Path) -> Result<Connection, Error> {
    let flags = OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    let connection = Connection::open_with_flags(path, flags)?;
    connection.execute_batch("PRAGMA trusted_schema = OFF;")?;
    Ok(connection)
}

pub(super) fn check_integrity(connection: &Connection) -> Result<(), Error> {
    let result: String = connection.query_row("PRAGMA quick_check(1)", [], |r| r.get(0))?;
    if result == "ok" { Ok(()) } else { Err(Error::BadCopy) }
}

#[derive(PartialEq)]
pub(super) struct Meta {
    pub(super) has_manifest: bool,
    pub(super) needs_key_file: bool,
    pub(super) vault_id: Id,
    pub(super) salt: [u8; SALT_LEN],
    pub(super) cost: Cost,
    pub(super) key: Vec<u8>,
}

impl Meta {
    pub(super) fn read(connection: &Connection) -> Result<Self, Error> {
        let application_id: i32 = connection.pragma_query_value(None, "application_id", |r| r.get(0))?;
        if application_id != APPLICATION_ID {
            return Err(Error::NotAVault);
        }
        let format: i32 = connection.pragma_query_value(None, "user_version", |r| r.get(0))?;
        let (has_manifest, needs_key_file) = match format {
            OLD_FORMAT => (false, false),
            OLD_FORMAT_WITH_KEY_FILE => (false, true),
            FORMAT => (true, false),
            FORMAT_WITH_KEY_FILE => (true, true),
            _ => return Err(Error::NewerFormat),
        };
        let sql = "SELECT vault_id, salt, memory_kib, passes, lanes, key FROM meta";
        Ok(connection.query_row(sql, [], |r| {
            Ok(Meta {
                has_manifest,
                needs_key_file,
                vault_id: r.get(0)?,
                salt: r.get(1)?,
                cost: Cost { memory_kib: r.get(2)?, passes: r.get(3)?, lanes: r.get(4)? },
                key: r.get(5)?,
            })
        })?)
    }

    pub(super) fn unlock(&self, password: &str, key_file: Option<&Key>) -> Result<Key, Error> {
        let key_file = key_file.filter(|_| self.needs_key_file);
        if self.needs_key_file && key_file.is_none() {
            return Err(Error::NeedsKeyFile);
        }
        let master = crypto::derive_key(password, &self.salt, self.cost, key_file)?;
        Ok(Key::from_slice(&crypto::decrypt(&master, &self.key_context(), &self.key)?)?)
    }

    /// Differs by format: a vault cannot be passed off as an old one to skip its manifest.
    pub(super) fn key_context(&self) -> Vec<u8> {
        if self.has_manifest { key_context(&self.vault_id) } else { [b"lacre/1/key/", &self.vault_id[..]].concat() }
    }

    pub(super) fn check_manifest(&self, connection: &Connection, key: &Key, found: [u8; 32]) -> Result<(), Error> {
        if !self.has_manifest {
            return Ok(());
        }
        let sealed: Vec<u8> =
            connection.query_row("SELECT data FROM manifest", [], |r| r.get(0)).map_err(|_| Error::Tampered)?;
        match crypto::decrypt(key, &manifest_context(&self.vault_id), &sealed) {
            Ok(expected) if **expected == found => Ok(()),
            _ => Err(Error::Tampered),
        }
    }
}

pub(super) fn store_key(
    tx: &Transaction,
    vault_id: &Id,
    key: &Key,
    password: &str,
    key_file: Option<&Key>,
    cost: Cost,
) -> Result<(), Error> {
    let salt: [u8; SALT_LEN] = crypto::random_bytes()?;
    let master = crypto::derive_key(password, &salt, cost, key_file)?;
    tx.pragma_update(None, "user_version", if key_file.is_some() { FORMAT_WITH_KEY_FILE } else { FORMAT })?;
    let sealed = crypto::encrypt(&master, &key_context(vault_id), key.as_bytes())?;
    tx.execute(
        "INSERT OR REPLACE INTO meta (id, vault_id, salt, memory_kib, passes, lanes, key)
         VALUES (1, ?1, ?2, ?3, ?4, ?5, ?6)",
        params![vault_id, salt, cost.memory_kib, cost.passes, cost.lanes, sealed],
    )?;
    Ok(())
}

/// Authenticates the whole set of items: each one alone cannot tell that another is gone or old.
pub(super) fn seal(tx: &Transaction, vault_id: &Id, key: &Key) -> Result<(), Error> {
    let data = crypto::encrypt(key, &manifest_context(vault_id), &digest(tx)?)?;
    tx.execute_batch(
        "CREATE TABLE IF NOT EXISTS manifest (id INTEGER PRIMARY KEY CHECK (id = 1), data BLOB NOT NULL) STRICT",
    )?;
    tx.execute("INSERT OR REPLACE INTO manifest (id, data) VALUES (1, ?1)", [data])?;
    Ok(())
}

pub(super) const ITEMS: &str = "SELECT id, data FROM items ORDER BY id";

pub(super) fn digest(connection: &Connection) -> Result<[u8; 32], Error> {
    let mut hash = Sha256::new();
    let mut query = connection.prepare(ITEMS)?;
    let mut rows = query.query([])?;
    while let Some(row) = rows.next()? {
        add_to_digest(&mut hash, &row.get(0)?, row.get_ref(1)?.as_blob().map_err(rusqlite::Error::from)?);
    }
    Ok(hash.finalize().into())
}

pub(super) fn add_to_digest(hash: &mut Sha256, id: &Id, data: &[u8]) {
    hash.update(id);
    hash.update((data.len() as u64).to_le_bytes());
    hash.update(data);
}

pub(super) fn read_items(connection: &Connection, key: &Key) -> Result<Vec<(Id, Item)>, Error> {
    read_items_with(connection, key, |_| {})
}

pub(super) fn read_items_with(
    connection: &Connection,
    key: &Key,
    mut each: impl FnMut(usize),
) -> Result<Vec<(Id, Item)>, Error> {
    let tx = connection.unchecked_transaction()?;
    let mut hash = Sha256::new();
    let mut query = tx.prepare(ITEMS)?;
    let mut rows = query.query([])?;
    let mut items = Vec::new();
    while let Some(row) = rows.next()? {
        let id: Id = row.get(0)?;
        let data: Vec<u8> = row.get(1)?;
        add_to_digest(&mut hash, &id, &data);
        items.push((id, open_item(key, &id, &data)?));
        each(items.len());
    }
    Meta::read(&tx)?.check_manifest(&tx, key, hash.finalize().into())?;
    Ok(items)
}

pub(super) fn seal_item(key: &Key, id: &Id, item: &Item) -> Result<Vec<u8>, crypto::Error> {
    crypto::encrypt(key, &item_context(id), &item.to_bytes())
}

pub(super) fn open_item(key: &Key, id: &Id, data: &[u8]) -> Result<Item, crypto::Error> {
    let plain = crypto::decrypt(key, &item_context(id), data)?;
    Item::from_bytes(&plain).map_err(|_| crypto::Error::Unopened)
}

pub(super) fn key_context(vault_id: &Id) -> Vec<u8> {
    [b"keepo/2/key/", &vault_id[..]].concat()
}

pub(super) fn manifest_context(vault_id: &Id) -> Vec<u8> {
    [b"keepo/2/manifest/", &vault_id[..]].concat()
}

pub(super) fn item_context(id: &Id) -> Vec<u8> {
    [b"lacre/1/item/", &id[..]].concat()
}
