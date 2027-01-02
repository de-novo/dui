//! Reads a stored run that has a component's name where the path of a screen belongs as if it had
//! the path. The run itself stays as it is.
use super::{CommentItem, ScreenItem};
use dui_core::{model::Screen, screen_names::OldScreenNames};
use std::{collections::BTreeMap, fs, path::Path};

/// The names of a run, or none when its directory is gone.
fn names_of(run_dir: &Path) -> OldScreenNames {
    let graph = fs::read(run_dir.join("graph.json"))
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok());
    OldScreenNames::read(&graph.unwrap_or_default())
}

/// Whether a stored path can be a name, so that most runs need no look at their graph.
pub(super) fn is_name(path: &str) -> bool {
    !path.starts_with('/')
}

/// Gives the screens of a run their paths, and the IDs that go with them.
pub(super) fn restore_screens(screens: &mut [ScreenItem], run_dir: &Path) {
    let native = |screen: &ScreenItem| screen.native_source.is_some();
    if !screens.iter().any(|s| !native(s) && is_name(&s.path)) {
        return;
    }
    let names = names_of(run_dir);
    let restore = |path: &mut String| {
        let template = names.template(path)?.to_owned();
        *path = template;
        Some(())
    };
    for screen in screens.iter_mut().filter(|screen| !native(screen)) {
        if restore(&mut screen.path).is_some() {
            screen.id = Screen::derive_id(&screen.path).as_str().to_owned();
        }
        for link in &mut screen.outgoing {
            restore(&mut link.from_path);
            restore(&mut link.to_path);
        }
    }
    screens.sort_by(|a, b| a.path.cmp(&b.path));
}

/// Moves each comment to the path that its own run gives the screen.
pub(super) fn restore_comments(comments: &mut [CommentItem], dui_home: &Path) {
    let mut runs: BTreeMap<(String, String), OldScreenNames> = BTreeMap::new();
    for comment in comments {
        let Some(stored) = comment.screen_path.as_deref().filter(|p| is_name(p)) else {
            continue;
        };
        let of_name = Screen::derive_id(stored);
        if comment
            .screen_id
            .as_deref()
            .is_some_and(|id| id != of_name.as_str())
        {
            // A native screen, whose ID also depends on its declaration.
            continue;
        }
        let run = (comment.project_id.clone(), comment.run_id.clone());
        let names = runs.entry(run).or_insert_with_key(|(project, run)| {
            let projects = dui_home.join("projects").join(project);
            names_of(&projects.join("runs").join(run))
        });
        let Some(template) = names.template(stored) else {
            continue;
        };
        if comment.target_label == stored {
            comment.target_label = template.to_owned();
        }
        if comment.screen_id.is_some() {
            comment.screen_id = Some(Screen::derive_id(template).as_str().to_owned());
        }
        comment.screen_path = Some(template.to_owned());
    }
}

#[cfg(test)]
pub(super) mod tests {
    use crate::store::{NewCommentAnchor, add_comment, load_workspace};
    use dui_core::model::{Project, Screen};
    use rusqlite::{Connection, params};
    use serde_json::json;
    use std::{fs, path::Path};

    const SCHEMA: &str = include_str!("../../../../packages/db/migrations/0001_initial.sql");
    const HOME: &str = "/";
    const TEMPLATE: &str = "/orders/:id";

    pub(in crate::store) struct Store {
        dir: tempfile::TempDir,
        db: Connection,
        pub(in crate::store) project: String,
    }

    impl Store {
        pub(in crate::store) fn new() -> Self {
            let dir = tempfile::tempdir().expect("test fixture");
            let db = Connection::open(dir.path().join("dui.db")).expect("test fixture");
            db.execute_batch(SCHEMA).expect("test fixture");
            let project = Project::new("/repo", "demo").expect("test fixture");
            let project = project.id().as_str().to_owned();
            for sql in [
                "INSERT INTO projects (id, display_name, primary_root) VALUES (?1, 'demo', '/repo')",
                "INSERT INTO worktrees (id, project_id, path, app_relative, branch) VALUES ('w', ?1, '/repo', '.', 'main')",
                "INSERT INTO commits (id, project_id, git_sha, dirty, tree_digest) VALUES ('c', ?1, 'abc', 0, NULL)",
            ] {
                db.execute(sql, params![&project]).expect("test fixture");
            }
            Self { dir, db, project }
        }

        pub(in crate::store) fn home(&self) -> &Path {
            self.dir.path()
        }

        /// A run of the home screen, which links to the screens stored under `paths`, all of them
        /// for the template that the graph has.
        pub(in crate::store) fn run(&self, id: &str, at: i64, paths: &[(&str, &str)]) {
            self.db
                .execute(
                    "INSERT INTO runs (id, project_id, worktree_id, commit_id, kind_json, created_at_ms, environment_json, source_files_json)
                     VALUES (?1, ?2, 'w', 'c', '{\"kind\":\"map\"}', ?3, '{}', '[]')",
                    params![id, &self.project, at],
                )
                .expect("test fixture");
            let mut nodes = vec![json!({"kind": "screen", "label": HOME, "name": "Home"})];
            let home = Screen::derive_id(HOME);
            self.screen(id, HOME);
            for (path, template) in paths {
                nodes.push(json!({"kind": "screen", "label": path, "name": "OrderPage",
                    "routeTemplate": template}));
                self.screen(id, path);
                let end = |id: &str| json!({"kind": "screen", "screen_id": id}).to_string();
                self.db
                    .execute(
                        "INSERT OR IGNORE INTO edges (id, run_id, from_json, to_json, source, observed_widths_json)
                         VALUES (?1, ?2, ?3, ?4, 'extracted', '[]')",
                        params![
                            format!("{id} {path}"),
                            id,
                            end(home.as_str()),
                            end(Screen::derive_id(path).as_str())
                        ],
                    )
                    .expect("test fixture");
            }
            let dir = self.home().join("projects").join(&self.project);
            let dir = dir.join("runs").join(id);
            fs::create_dir_all(&dir).expect("test fixture");
            let graph = json!({"nodes": nodes}).to_string();
            fs::write(dir.join("graph.json"), graph).expect("test fixture");
        }

        fn screen(&self, run: &str, path: &str) {
            let id = Screen::derive_id(path);
            for (sql, first, second) in [
                (
                    "INSERT OR IGNORE INTO screens (id, path, origin_json) VALUES (?1, ?2, '{\"kind\":\"entry\"}')",
                    id.as_str(),
                    path,
                ),
                (
                    "INSERT OR IGNORE INTO run_screens (run_id, screen_id) VALUES (?1, ?2)",
                    run,
                    id.as_str(),
                ),
            ] {
                self.db
                    .execute(sql, params![first, second])
                    .expect("test fixture");
            }
        }

        fn comment(&self, run: &str, path: &str) {
            let anchor = NewCommentAnchor::Screen {
                id: Screen::derive_id(path).as_str().to_owned(),
                path: path.to_owned(),
            };
            add_comment(self.home(), &self.project, run, anchor, "r", "Look")
                .expect("test fixture");
        }
    }

    #[test]
    fn an_old_run_shows_the_template_and_its_comments_stay_with_the_screen() {
        let store = Store::new();
        store.run("old", 1, &[("OrderPage", TEMPLATE)]);
        store.run("new", 2, &[(TEMPLATE, TEMPLATE)]);
        store.comment("old", "OrderPage");
        store.comment("new", TEMPLATE);
        let shown = load_workspace(store.home()).expect("workspace");
        assert_eq!(shown.runs.len(), 2);
        let id = Screen::derive_id(TEMPLATE);
        for run in &shown.runs {
            let screens = run.screens.iter().map(|s| (s.path.as_str(), s.id.as_str()));
            let home = Screen::derive_id(HOME);
            assert!(screens.eq([(HOME, home.as_str()), (TEMPLATE, id.as_str())]));
            assert_eq!(run.screens[0].outgoing[0].to_path, TEMPLATE);
        }
        assert_eq!(
            shown.open_comments_by_screen(&store.project),
            [(id.as_str().to_owned(), 2)].into()
        );
        for comment in &shown.comments {
            assert_eq!(comment.screen_path.as_deref(), Some(TEMPLATE));
            assert_eq!(comment.target_label, TEMPLATE);
        }
        let stored: i64 = store
            .db
            .query_row(
                "SELECT count(*) FROM run_screens r JOIN screens s ON s.id = r.screen_id
                 WHERE r.run_id = 'old' AND s.path = 'OrderPage'",
                [],
                |row| row.get(0),
            )
            .expect("stored run");
        assert_eq!(stored, 1, "a stored run is never rewritten");
    }

    #[test]
    fn a_comment_on_an_old_run_can_be_read_everywhere() {
        let store = Store::new();
        store.run("old", 1, &[("OrderPage", TEMPLATE)]);
        store.comment("old", TEMPLATE);
        let shown = load_workspace(store.home()).expect("workspace");
        assert_eq!(shown.comments[0].screen_path.as_deref(), Some(TEMPLATE));
    }

    #[test]
    fn a_name_of_two_templates_and_a_run_without_its_directory_stay_as_they_are() {
        let store = Store::new();
        store.run(
            "two",
            1,
            &[("OrderPage", TEMPLATE), ("OrderPage", "/b/:id")],
        );
        store.run("gone", 2, &[("OrderPage", TEMPLATE)]);
        for run in ["two", "gone"] {
            store.comment(run, "OrderPage");
        }
        let runs = store.home().join("projects").join(&store.project);
        fs::remove_dir_all(runs.join("runs").join("gone")).expect("test fixture");
        let shown = load_workspace(store.home()).expect("workspace");
        for run in &shown.runs {
            assert_eq!(run.screens[1].path, "OrderPage");
        }
        for comment in &shown.comments {
            assert_eq!(comment.screen_path.as_deref(), Some("OrderPage"));
        }
    }
}
