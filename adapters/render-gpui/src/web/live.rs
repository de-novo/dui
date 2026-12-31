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

    async fn picture(
        &self,
        query: &LiveQuery,
        number: u64,
        model: &str,
    ) -> Result<Archive, String> {
        let path = format!("/api/live/fonts?number={number}&slot=");
        let index: serde_json::Value =
            serde_json::from_str(&self.text(&format!("{path}index")).await?)
                .map_err(|e| e.to_string())?;
        let mut files = Vec::new();
        let mut total = 0;
        let count = index["files"]
            .as_u64()
            .filter(|n| *n <= 16)
            .ok_or("Invalid local font count")?;
        for slot in 0..count {
            let file = crate::font_file(&format!("{path}{slot}")).await?;
            total += file.len();
            if file.len() > 8 * 1024 * 1024 || total > 24 * 1024 * 1024 {
                return Err("Local font limit exceeded".into());
            }
            files.push(file.into());
        }
        let mut archive = Archive::read_with_fonts(model, &index, &files)?;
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
