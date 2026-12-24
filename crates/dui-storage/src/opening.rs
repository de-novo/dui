//! Owns bringing up the database file, one process at a time.

use super::{migrations::apply_migrations, query::db_err};
use dui_core::storage::StoreResult;
use rusqlite::Connection;
use std::{
    fs::{File, OpenOptions},
    os::unix::fs::OpenOptionsExt,
    path::Path,
};

/// Opens `dui.db` in `dui_home` and brings its schema up to date. Says which migrations ran.
pub(crate) fn open_database(dui_home: &Path) -> StoreResult<(Connection, Vec<String>)> {
    let turn = wait_for_turn(dui_home)?;
    let mut conn = Connection::open(dui_home.join("dui.db")).map_err(db_err)?;
    conn.execute_batch(
        "PRAGMA busy_timeout = 10000;
         PRAGMA journal_mode = WAL;
         PRAGMA synchronous = NORMAL;
         PRAGMA foreign_keys = ON;",
    )
    .map_err(db_err)?;
    let applied = apply_migrations(&mut conn)?;
    drop(turn);
    Ok((conn, applied))
}

/// The switch of a new database to its write-ahead log fails at once while another connection
/// reads the file; SQLite does not wait its busy timeout there. So the processes take turns.
/// The system gives the turn back when the file closes, also after a crash.
fn wait_for_turn(dui_home: &Path) -> StoreResult<File> {
    let turn = OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .mode(0o600)
        .open(dui_home.join("dui.db.lock"))
        .map_err(db_err)?;
    turn.lock().map_err(db_err)?;
    Ok(turn)
}

#[cfg(test)]
mod tests {
    use super::wait_for_turn;
    use crate::SqliteStore;
    use rusqlite::Connection;
    use std::{sync::Barrier, thread, time::Duration};

    #[test]
    fn an_opener_waits_while_another_switches_the_new_database() {
        let home = tempfile::tempdir().unwrap();
        let turn = wait_for_turn(home.path()).unwrap();
        let switching = Connection::open(home.path().join("dui.db")).unwrap();
        switching.execute_batch("BEGIN IMMEDIATE").unwrap();
        thread::scope(|scope| {
            let opener = scope.spawn(|| SqliteStore::open(home.path()).map(|(_, applied)| applied));
            // Without a turn the opener fails in this time.
            thread::sleep(Duration::from_millis(100));
            switching.execute_batch("COMMIT").unwrap();
            drop(turn);
            assert_eq!(opener.join().unwrap().unwrap().len(), 2);
        });
    }

    #[test]
    fn many_openers_at_once_make_one_archive() {
        const OPENERS: usize = 20;
        let home = tempfile::tempdir().unwrap();
        let start = Barrier::new(OPENERS);
        let made = thread::scope(|scope| {
            let openers: Vec<_> = (0..OPENERS)
                .map(|_| {
                    scope.spawn(|| {
                        start.wait();
                        SqliteStore::open(home.path()).unwrap().1.len()
                    })
                })
                .collect();
            openers
                .into_iter()
                .map(|opener| opener.join().unwrap())
                .filter(|&applied| applied > 0)
                .count()
        });
        assert_eq!(made, 1);
    }
}
