//! Writes the small copies of captures that map cards draw.

use serde_json::{Value, json};
use std::{collections::BTreeSet, fs, path::Path};

/// Writes the missing thumbnails of `images` in `out`, a few at a time, and says how many it
/// wrote and how long that took.
pub(super) fn thumbnails(out: &Path, images: &BTreeSet<&str>) -> Value {
    let started = std::time::Instant::now();
    let todo: Vec<&str> = images
        .iter()
        .copied()
        .filter(|image| !out.join(dui_app::thumbnail::name(image)).is_file())
        .collect();
    let next = std::sync::atomic::AtomicUsize::new(0);
    let made = std::sync::atomic::AtomicUsize::new(0);
    let workers = std::thread::available_parallelism().map_or(1, |n| n.get().min(8));
    std::thread::scope(|scope| {
        for _ in 0..workers.min(todo.len()) {
            let (todo, next, made) = (&todo, &next, &made);
            scope.spawn(move || {
                while let Some(image) =
                    todo.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed))
                {
                    let Ok(png) = fs::read(out.join(image)) else {
                        continue;
                    };
                    if let Ok(Some(thumb)) = dui_app::thumbnail::make(&png)
                        && fs::write(out.join(dui_app::thumbnail::name(image)), thumb).is_ok()
                    {
                        made.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    }
                }
            });
        }
    });
    json!({
        "made": made.into_inner(),
        "ms": u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX),
    })
}
