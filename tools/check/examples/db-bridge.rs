//! Exercise the public Drizzle API against the same SQLite files as the CLI.
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    fmt::Write,
    fs,
    path::{Path, PathBuf},
    process::Command,
};
type Result<T = ()> = std::result::Result<T, Box<dyn std::error::Error>>;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}
fn output(cmd: &mut Command) -> Result<Value> {
    let result = cmd.output()?;
    if !result.status.success() {
        return Err(format!(
            "command failed: {}",
            String::from_utf8_lossy(&result.stderr)
        )
        .into());
    }
    Ok(serde_json::from_slice(&result.stdout)?)
}

// Node loads the package's TypeScript entry and binds its actual Drizzle
// methods. Generate only calls and return values. Rust owns all fixtures,
// ordering, file operations and assertions.
fn drizzle(path: &Path, rows: &[(&str, Value)]) -> Result<Value> {
    let mut bindings = String::from(
        "import {openDuiDatabase,schema} from './src/index.ts';\nconst handle=openDuiDatabase(process.argv[1]);\n",
    );
    for (table, row) in rows {
        writeln!(
            bindings,
            "await handle.db.insert(schema.{table}).values({row});"
        )?;
    }
    bindings.push_str("console.log(JSON.stringify([handle.appliedMigrations,await handle.listHistory()]));\nhandle.close();");
    output(
        Command::new("node")
            .current_dir(root().join("packages/db"))
            .args(["--input-type=module-typescript", "--eval", &bindings])
            .arg(path),
    )
}

#[cfg_attr(test, test)]
fn migrations_apply_once_and_history_survives_reopen() -> Result {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("dui.db");
    let project = "a".repeat(64);
    let worktree = "b".repeat(64);
    let commit = "c".repeat(64);
    let first = drizzle(
        &path,
        &[
            (
                "projects",
                json!({"id":project,"displayName":"demo","primaryRoot":"/repo/demo"}),
            ),
            (
                "worktrees",
                json!({"id":worktree,"projectId":project,"path":"/repo/demo","appRelative":"","branch":"main"}),
            ),
            (
                "commits",
                json!({"id":commit,"projectId":project,"gitSha":"abcdef1","dirty":false,"treeDigest":null}),
            ),
            (
                "runs",
                json!({"id":"0001-run","projectId":project,"worktreeId":worktree,"commitId":commit,
         "kindJson":{"kind":"capture"},"createdAtMs":1795200000000_i64,
         "environmentJson":{"os":"macos","duiVersion":"0.0.2","versions":{}},"sourceFilesJson":["src/App.tsx"]}),
            ),
        ],
    )?;
    assert_eq!(first[0], json!(["0001_initial"]));
    let second = drizzle(&path, &[])?;
    assert_eq!(second[0], json!([]));
    assert_eq!(first[1], second[1]);
    assert_eq!(second[1].as_array().expect("history").len(), 1);
    let row = &second[1][0];
    assert_eq!(row["projectName"], "demo");
    assert_eq!(row["branch"], "main");
    assert_eq!(row["dirty"], false);
    Ok(())
}

fn cli() -> Result<PathBuf> {
    let build = Command::new("cargo")
        .current_dir(root())
        .args([
            "build",
            "--locked",
            "--bin",
            "dui",
            "--message-format=json-render-diagnostics",
        ])
        .output()?;
    if !build.status.success() {
        return Err(String::from_utf8(build.stderr)?.into());
    }
    for line in build
        .stdout
        .split(|b| *b == b'\n')
        .filter(|s| !s.is_empty())
    {
        let message: Value = serde_json::from_slice(line)?;
        if message["target"]["name"] == "dui"
            && let Some(path) = message["executable"].as_str()
        {
            return Ok(path.into());
        }
    }
    Err("Cargo returned no dui executable".into())
}

#[cfg_attr(test, test)]
fn cli_import_drizzle_read_and_lossless_rebuild() -> Result {
    let binary = cli()?;
    let home = tempfile::tempdir()?;
    let state = home.path().join(".dui");
    let project_root = "/repo/sample-app";
    let project = format!("{:x}", Sha256::digest(project_root.as_bytes()));
    let id = "0001795200000000-r1";
    let dir = state.join("projects").join(&project);
    let run = dir.join("runs").join(id);
    fs::create_dir_all(&run)?;
    fs::write(
        dir.join("project.json"),
        json!({"name":"sample-app"}).to_string(),
    )?;
    fs::write(run.join("snapshot.json"),json!({"id":id,"projectId":project,"projectName":"sample-app",
        "projectRoot":project_root,"worktree":project_root,"app":"","branch":"main","commit":"1234567","dirty":false,
        "timestampMs":1795200000000_i64}).to_string())?;
    fs::write(run.join("report.json"),json!({"os":"macos","compiler":"7.0.2","cells":[
        {"path":"/","scenario":"default","state":"s0","width":1280,"planIndex":0,"status":"verified"}]}).to_string())?;
    let history = || {
        output(
            Command::new(&binary)
                .env("HOME", home.path())
                .arg("history"),
        )
    };
    let first = history()?;
    assert_eq!(first["snapshots"].as_array().expect("snapshots").len(), 1);
    assert_eq!(first["snapshots"][0]["projectName"], "sample-app");
    let db = state.join("dui.db");
    assert!(db.is_file());
    let rows = drizzle(&db, &[])?;
    assert_eq!(rows[0], json!([]));
    assert_eq!(rows[1].as_array().expect("rows").len(), 1);
    assert_eq!(rows[1][0]["runId"], id);
    assert_eq!(rows[1][0]["projectName"], "sample-app");
    assert_eq!(rows[1][0]["branch"], "main");
    for name in ["dui.db", "dui.db-wal", "dui.db-shm"] {
        let path = state.join(name);
        if path.try_exists()? {
            fs::remove_file(path)?
        }
    }
    let rebuilt = history()?;
    assert_eq!(rebuilt["snapshots"][0]["id"], id);
    assert_eq!(rebuilt["snapshots"], first["snapshots"]);
    assert_eq!(drizzle(&db, &[])?, rows);
    Ok(())
}

#[cfg(not(test))]
fn main() -> Result {
    migrations_apply_once_and_history_survives_reopen()?;
    cli_import_drizzle_read_and_lossless_rebuild()
}
