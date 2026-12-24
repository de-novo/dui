//! Asks `dui open` for the changes of the shown screen, one long request after another.

use crate::{archive_image, download, resolve_member_url};
use dui_render_gpui::viewer::{
    Archive, Viewer,
    live::{LiveAnswer, LiveCondition, LiveQuery},
};
use gpui::{AsyncWindowContext, Context, WeakEntity, Window};
use serde_json::{Value, json};
use std::time::Duration;

/// How soon another selected screen is followed instead.
const SELECTION_CHECK: Duration = Duration::from_millis(150);
/// How long a server that does not answer is left alone.
const RETRY: Duration = Duration::from_secs(1);

pub fn now_ms() -> f64 {
    web_sys::js_sys::Date::now()
}

/// Follows the shown screen as long as the viewer lives.
pub fn follow(manifest: web_sys::Url, window: &mut Window, cx: &mut Context<Viewer>) {
    cx.spawn_in(window, async move |viewer, cx| {
        let mut followed: Option<LiveQuery> = None;
        while let Ok(query) = viewer.update(cx, |viewer, _| viewer.live_query()) {
            if query != followed
                && let Some(query) = query.clone()
            {
                let (viewer, manifest) = (viewer.clone(), manifest.clone());
                cx.spawn(async move |cx| follow_screen(&viewer, &manifest, &query, cx).await)
                    .detach();
            }
            followed = query;
            cx.background_executor().timer(SELECTION_CHECK).await;
        }
    })
    .detach();
}

/// Ends when the viewer shows another screen.
async fn follow_screen(
    viewer: &WeakEntity<Viewer>,
    manifest: &web_sys::Url,
    query: &LiveQuery,
    cx: &mut AsyncWindowContext,
) {
    let mut since = None;
    let mut drawn = None;
    loop {
        let answer = ask(manifest, query, since).await;
        let shown = viewer.update(cx, |viewer, _| viewer.live_query());
        if !shown.is_ok_and(|shown| shown.as_ref() == Some(query)) {
            return;
        }
        let answer = match answer {
            Ok(answer) if answer["screen"] == query.screen.as_str() => answer,
            Ok(_) => continue,
            Err(_) => {
                cx.background_executor().timer(RETRY).await;
                continue;
            }
        };
        let news = since != answer["revision"].as_u64();
        since = answer["revision"].as_u64();
        let number = answer["picture"]["number"].as_u64();
        let mut picture = None;
        if let Some(new) = number.filter(|_| number != drawn) {
            // A newer picture may have replaced this one meanwhile; the next answer names it.
            let Ok((archive, times)) = load(manifest, query, new, &answer).await else {
                continue;
            };
            drawn = number;
            picture = Some((new, archive, times));
        }
        let Some(condition) = LiveCondition::parse(&answer).filter(|_| news) else {
            continue;
        };
        let answer = LiveAnswer {
            screen: query.screen.clone(),
            condition,
            picture,
        };
        let _ = viewer.update_in(cx, |viewer, window, cx| {
            viewer.apply_live(answer, now_ms, window, cx);
        });
    }
}

async fn ask(
    manifest: &web_sys::Url,
    query: &LiveQuery,
    since: Option<u64>,
) -> Result<Value, String> {
    let url = web_sys::Url::new_with_base("/api/live", &manifest.href())
        .map_err(|_| "Invalid live address")?;
    let search = url.search_params();
    search.set("run", &query.entry.key);
    search.set("screen", &query.screen);
    search.set("width", &query.viewport.0.to_string());
    search.set("height", &query.viewport.1.to_string());
    if let Some(since) = since {
        search.set("since", &since.to_string());
    }
    serde_json::from_str(&download(&url.href()).await?).map_err(|error| error.to_string())
}

/// The numbered picture with its images, and how long its steps took.
async fn load(
    manifest: &web_sys::Url,
    query: &LiveQuery,
    number: u64,
    answer: &Value,
) -> Result<(Archive, Value), String> {
    let mut times = answer["picture"]["times"].clone();
    let started = now_ms();
    let url = web_sys::Url::new_with_base("/api/live/model", &manifest.href())
        .map_err(|_| "Invalid live address")?;
    url.search_params().set("number", &number.to_string());
    let text = download(&url.href()).await?;
    let fetched = now_ms();
    let mut archive = Archive::read(&text)?;
    let read = now_ms();
    let base = resolve_member_url(manifest, &query.entry.archive)?;
    archive
        .load_images(async |name, limit| archive_image(&base, name, limit).await)
        .await;
    times["heardAtMs"] = json!(started);
    times["fetchMs"] = json!(fetched - started);
    times["readMs"] = json!(read - fetched);
    times["imagesMs"] = json!(now_ms() - read);
    Ok((archive, times))
}
