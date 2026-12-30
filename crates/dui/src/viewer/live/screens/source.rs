//! Where the screens of a run come from.

use crate::viewer::{execution::ExecutionWork, hot_reload::HotSession, live::Frame};
use std::{path::PathBuf, sync::Arc};

/// The screens of a run, as its source has them now.
pub(in crate::viewer) struct ScreenSource {
    pub(in crate::viewer) session: HotSession,
    pub(in crate::viewer) archive_root: PathBuf,
    pub(in crate::viewer) asset_root: PathBuf,
}

impl ScreenSource {
    /// In the order of the map.
    pub(in crate::viewer::live) fn names(&self) -> Vec<String> {
        self.session
            .execution_snapshot()
            .map(|(_, model, _)| {
                let screens = &model.source().screens;
                screens.iter().map(|screen| screen.id.clone()).collect()
            })
            .unwrap_or_default()
    }

    /// The execution of `screen`, against the model that the source has now.
    pub(in crate::viewer) fn work(
        &self,
        screen: &str,
        frame: &Frame,
    ) -> Result<ExecutionWork, String> {
        let (revision, model, source_edit_ns) = self
            .session
            .execution_snapshot()
            .ok_or("watch-state-poisoned")?;
        let screens = &model.source().screens;
        let known = screens
            .iter()
            .find(|known| known.id == screen)
            .ok_or("screen-not-found")?;
        let mut work = ExecutionWork {
            background: false,
            asset_root: self.asset_root.clone(),
            component: known.component.clone(),
            screen: Some(known.id.clone()),
            route: known.route.clone(),
            state: None,
            time: Default::default(),
            width: frame.width,
            height: Some(frame.height),
            revision,
            source_edit_ns,
            host_language: crate::os_language::preferred_language(),
            host_scrollbar: crate::os_scrollbar::environment(),
            inputs_hash: None,
            archive_root: self.archive_root.clone(),
            model: Arc::clone(&model),
        };
        work.fix_inputs()?;
        Ok(work)
    }
}
