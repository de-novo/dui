//! First half of the windowless layout comparison. See the matching test in dui.
use gpui::{PlatformTextSystem, TextSystem, WindowTextSystem};
use std::{borrow::Cow, fs, path::Path, rc::Rc, sync::Arc};

#[test]
#[ignore = "requires DUI_LAYOUT_LIST of expanded models"]
fn web_layouts() {
    let list = fs::read_to_string(std::env::var("DUI_LAYOUT_LIST").expect("list")).expect("list");
    crate::installed_fonts::WEB_TEST.set(true);
    let platform =
        Arc::new(gpui_renderer_wgpu::CosmicTextSystem::new_without_system_fonts("IBM Plex Sans"));
    platform
        .add_fonts(
            crate::web_faces()
                .map(Cow::Borrowed)
                .into_iter()
                .chain([Cow::Borrowed(
                    &include_bytes!("../fonts/DroidSansFallback.ttf")[..],
                )])
                .collect(),
        )
        .expect("web fonts");
    crate::text_shadow::install_for_layout(platform.clone());
    let system = Arc::new(TextSystem::new(platform));
    for row in list.lines() {
        let fields: Vec<_> = row.split('\t').collect();
        let [file, width, height, out] = fields[..] else {
            panic!("bad line {row}")
        };
        let source = serde_json::from_slice(&fs::read(file).expect(file)).expect(file);
        let model = dui_core::source_model::unshare_styles(source).expect(file);
        if !crate::page_fonts::mono::loaded() && crate::page_fonts::mono::needed(&model) {
            assert!(crate::page_fonts::mono::provide(
                include_bytes!("../fonts/RobotoMono.ttf").to_vec()
            ));
        }
        let env = crate::card_env(
            &model,
            width.parse().expect("width"),
            height.parse().expect("height"),
            Path::new(file).parent().map(Path::to_owned),
        );
        let text = Rc::new(WindowTextSystem::new(system.clone()));
        let layout = crate::layout_shared(&model, &env, None, text).expect(file);
        fs::write(
            out,
            serde_json::to_vec(&(env.root_font_size, layout.tree)).expect("tree"),
        )
        .expect(out);
    }
}
