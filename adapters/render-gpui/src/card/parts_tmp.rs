//! Temporary: what each part of a card holds.
use super::*;
use crate::memory::{Counted, held};
use std::sync::Arc;
#[global_allocator]
static MEMORY: Counted = Counted;

#[test]
fn parts() {
    let fonts: Arc<dyn gpui::PlatformTextSystem> =
        Arc::new(gpui_platform_apple::AppleTextSystem::new());
    fonts
        .add_fonts(vec![damascene_fonts_roboto::ROBOTO_REGULAR.into()])
        .unwrap();
    let text = Rc::new(gpui::WindowTextSystem::new(Arc::new(
        gpui::TextSystem::new(fonts),
    )));
    let folder = std::path::PathBuf::from(std::env::var("PARTS").unwrap());
    let mut sums = std::collections::BTreeMap::<&str, usize>::new();
    let mut paths: Vec<_> = std::fs::read_dir(&folder)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e == "json"))
        .collect();
    paths.sort();
    for round in 0..2 {
        for path in &paths {
            let bytes = std::fs::read(path).unwrap();
            let start = held();
            let model: Value = serde_json::from_slice(&bytes).unwrap();
            let value = held() - start;
            let env = card_env(&model, 1440.0, 900.0, Some(folder.clone()));
            let before = held();
            let started = std::time::Instant::now();
            let card = Card::lay_out(&model, &env, None, text.clone()).unwrap();
            let time = started.elapsed().as_millis();
            let all = held() - before;
            let mut line = vec![("text", bytes.len()), ("value", value), ("card", all)];
            let Card {
                layout,
                mut context,
                report,
                kept,
                ..
            } = card;
            let mut part = |name: &'static str, drop_it: &mut dyn FnMut()| {
                let h = held();
                drop_it();
                line.push((name, h - held()));
            };
            let (mut layout, mut report, mut kept) = (Some(layout), Some(report), Some(kept));
            part("report", &mut || drop(report.take()));
            part("kept", &mut || drop(kept.take()));
            part("nodes", &mut || drop(std::mem::take(&mut context.nodes)));
            part("drawings", &mut || drop(std::mem::take(&mut context.drawings)));
            part("styles", &mut || drop(std::mem::take(&mut context.styles)));
            part("maps", &mut || { context.opacities.clear(); context.parents.clear(); context.decorations.clear(); });
            let mut context = Some(context);
            part("context rest", &mut || drop(context.take()));
            let crate::shared::SharedLayout { tree, fonts, units, .. } = layout.take().unwrap();
            let (mut tree, mut fonts, mut units) = (Some(tree), Some(fonts), Some(units));
            line.push(("layout rest", {
                let all = all;
                let done: usize = line[3..].iter().map(|(_, b)| *b).sum();
                all.saturating_sub(done)
            }));
            let mut part = |name: &'static str, drop_it: &mut dyn FnMut()| {
                let h = held();
                drop_it();
                line.push((name, h - held()));
            };
            part("page fonts", &mut || drop(fonts.take()));
            part("units", &mut || drop(units.take()));
            part("tree", &mut || drop(tree.take()));
            if round == 1 {
                for (name, bytes) in &line {
                    *sums.entry(name).or_default() += bytes;
                }
                println!(
                    "{:<44} {time:>5} ms {}",
                    path.file_name().unwrap().to_string_lossy(),
                    line.iter()
                        .map(|(n, b)| format!("{n} {:.2}", *b as f64 / 1e6))
                        .collect::<Vec<_>>()
                        .join("  ")
                );
            }
        }
    }
    println!(
        "SUM over {}: {}",
        paths.len(),
        sums.iter()
            .map(|(n, b)| format!("{n} {:.1}", *b as f64 / 1e6))
            .collect::<Vec<_>>()
            .join("  ")
    );
}
