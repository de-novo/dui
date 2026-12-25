//! How the browser reaches the `dui open` server of its page.

use crate::{archive_image, download, resolve_member_url};
use dui_render_gpui::viewer::{
    Archive,
    live::{LiveQuery, LiveSource},
};

pub fn now_ms() -> f64 {
    web_sys::js_sys::Date::now()
}

/// The server of the manifest at this address.
pub struct PageServer(pub web_sys::Url);

impl LiveSource for PageServer {
    type Picture = Archive;

    async fn text(&self, path: &str) -> Result<String, String> {
        let url = web_sys::Url::new_with_base(path, &self.0.href())
            .map_err(|_| "Invalid live address")?;
        download(&url.href()).await
    }

    async fn picture(&self, query: &LiveQuery, model: &str) -> Result<Archive, String> {
        let mut archive = Archive::read(model)?;
        let base = resolve_member_url(&self.0, &query.entry.archive)?;
        archive
            .load_images(async |name, limit| archive_image(&base, name, limit).await)
            .await;
        Ok(archive)
    }

    fn now_ms() -> f64 {
        now_ms()
    }
}
