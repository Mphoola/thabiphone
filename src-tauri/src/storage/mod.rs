//! SQLite storage and its schema migrations.

mod devices;
pub mod history;

use std::path::Path;

use rusqlite::{Connection, OptionalExtension, params};

use crate::errors::EmulatorError;

/// Each entry upgrades the schema by one version. Never edit a released entry;
/// add a new one instead.
const MIGRATIONS: &[&str] = &[
    "CREATE TABLE settings (
        key   TEXT PRIMARY KEY NOT NULL,
        value TEXT NOT NULL
    ) STRICT;",
    // Only images that ThabiPhone downloaded and verified.
    "CREATE TABLE images (
        id           TEXT PRIMARY KEY NOT NULL,
        installed_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
    ) STRICT;",
    "CREATE TABLE devices (
        id         TEXT PRIMARY KEY NOT NULL DEFAULT (lower(hex(randomblob(8)))),
        name       TEXT NOT NULL,
        image_id   TEXT NOT NULL,
        memory_mb  INTEGER NOT NULL,
        cpu_cores  INTEGER NOT NULL,
        storage_mb INTEGER NOT NULL,
        resolution TEXT NOT NULL,
        frame_rate INTEGER NOT NULL,
        created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
    ) STRICT;",
    "CREATE TABLE history (
        id           INTEGER PRIMARY KEY,
        device_id    TEXT NOT NULL,
        action       TEXT NOT NULL,
        package      TEXT NOT NULL,
        name         TEXT NOT NULL,
        version      TEXT,
        version_code INTEGER NOT NULL,
        time         INTEGER NOT NULL DEFAULT (unixepoch())
    ) STRICT;
    CREATE INDEX history_of_device ON history (device_id);
    CREATE TRIGGER history_ends_with_device AFTER DELETE ON devices
    BEGIN DELETE FROM history WHERE device_id = OLD.id; END;",
    "ALTER TABLE devices ADD COLUMN vulkan INTEGER NOT NULL DEFAULT 0;",
    "ALTER TABLE devices ADD COLUMN camera INTEGER NOT NULL DEFAULT 0;
    ALTER TABLE devices ADD COLUMN microphone INTEGER NOT NULL DEFAULT 0;",
];

pub struct Database {
    connection: Connection,
}

impl Database {
    /// Opens the database file, creating it and its folder when missing.
    pub fn open(path: &Path) -> Result<Self, EmulatorError> {
        if let Some(folder) = path.parent() {
            std::fs::create_dir_all(folder).map_err(|error| {
                EmulatorError::StorageUnavailable(format!("{}: {error}", folder.display()))
            })?;
        }

        let mut connection = Connection::open(path)?;
        migrate(&mut connection, MIGRATIONS)?;
        Ok(Self { connection })
    }

    pub fn setting(&self, key: &str) -> Result<Option<String>, EmulatorError> {
        Ok(self
            .connection
            .query_row("SELECT value FROM settings WHERE key = ?1", [key], |row| {
                row.get(0)
            })
            .optional()?)
    }

    pub fn set_setting(&self, key: &str, value: &str) -> Result<(), EmulatorError> {
        self.connection.execute(
            "INSERT INTO settings (key, value) VALUES (?1, ?2)
             ON CONFLICT (key) DO UPDATE SET value = excluded.value",
            params![key, value],
        )?;
        Ok(())
    }

    pub fn images(&self) -> Result<Vec<String>, EmulatorError> {
        let mut statement = self
            .connection
            .prepare("SELECT id FROM images ORDER BY id")?;
        let ids = statement.query_map([], |row| row.get(0))?;
        Ok(ids.collect::<Result<_, _>>()?)
    }

    pub fn add_image(&self, id: &str) -> Result<(), EmulatorError> {
        self.connection.execute(
            "INSERT INTO images (id) VALUES (?1) ON CONFLICT (id) DO NOTHING",
            [id],
        )?;
        Ok(())
    }

    pub fn remove_image(&self, id: &str) -> Result<(), EmulatorError> {
        self.connection
            .execute("DELETE FROM images WHERE id = ?1", [id])?;
        Ok(())
    }
}

fn migrate(connection: &mut Connection, migrations: &[&str]) -> Result<(), EmulatorError> {
    let found: u32 = connection.pragma_query_value(None, "user_version", |row| row.get(0))?;
    let supported = migrations.len() as u32;

    if found > supported {
        return Err(EmulatorError::StorageTooNew { found, supported });
    }

    for (version, sql) in (found + 1..).zip(&migrations[found as usize..]) {
        let transaction = connection.transaction()?;
        transaction.execute_batch(sql)?;
        transaction.pragma_update(None, "user_version", version)?;
        transaction.commit()?;
        tracing::info!(version, "database migrated");
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn version(connection: &Connection) -> u32 {
        connection
            .pragma_query_value(None, "user_version", |row| row.get(0))
            .unwrap()
    }

    #[test]
    fn values_survive_closing_and_reopening_the_file() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("new folder").join("thabiphone.db");

        let database = Database::open(&path).unwrap();
        database.set_setting("theme", "light").unwrap();
        database.set_setting("theme", "dark").unwrap();
        drop(database);

        let reopened = Database::open(&path).unwrap();
        assert_eq!(reopened.setting("theme").unwrap().as_deref(), Some("dark"));
        assert_eq!(reopened.setting("missing").unwrap(), None);
    }

    #[test]
    fn migrations_run_once_and_only_the_new_ones() {
        let mut connection = Connection::open_in_memory().unwrap();
        let first = "CREATE TABLE a (id INTEGER);";
        let second = "CREATE TABLE b (id INTEGER);";

        migrate(&mut connection, &[first]).unwrap();
        // Running `first` again would fail, because table `a` exists.
        migrate(&mut connection, &[first]).unwrap();
        migrate(&mut connection, &[first, second]).unwrap();

        assert_eq!(version(&connection), 2);
    }

    #[test]
    fn a_failed_migration_leaves_nothing_behind() {
        let mut connection = Connection::open_in_memory().unwrap();

        let result = migrate(
            &mut connection,
            &["CREATE TABLE a (id INTEGER); THIS IS NOT SQL;"],
        );

        assert!(result.is_err());
        assert_eq!(version(&connection), 0);
        assert!(connection.prepare("SELECT * FROM a").is_err());
    }

    #[test]
    fn a_database_from_a_newer_app_is_refused() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("thabiphone.db");
        Connection::open(&path)
            .unwrap()
            .pragma_update(None, "user_version", 99)
            .unwrap();

        let error = Database::open(&path).err().unwrap();

        assert_eq!(error.code(), "storage_too_new");
    }
}
