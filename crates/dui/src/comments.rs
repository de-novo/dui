//! Owns running the review comment use cases against this machine's store.

use crate::{archive, sqlite_store::SqliteStore};
use dui_ports::{Reply, failure};
use serde_json::Value;

fn open_store() -> Result<SqliteStore, (u8, Value)> {
    let home = archive::home_dir()?;
    let (store, _) = SqliteStore::open(&home).map_err(|e| failure(3, &e.to_string()))?;
    Ok(store)
}

pub fn add(args: &Value) -> Reply {
    let mut store = open_store()?;
    dui_app::comments::add(&mut store, args)
}

pub fn list(args: &Value) -> Reply {
    let mut store = open_store()?;
    dui_app::comments::list(&mut store, args)
}

pub fn resolve(args: &Value) -> Reply {
    let mut store = open_store()?;
    dui_app::comments::resolve(&mut store, args)
}

pub fn reopen(args: &Value) -> Reply {
    let mut store = open_store()?;
    dui_app::comments::reopen(&mut store, args)
}
