use super::*;
use crate::test_support::*;
use serde_json::json;

#[test]
fn select_uses_selected_option_text_not_the_option_list() {
    let select = json!({
        "kind":"element",
        "tag":"select",
        "children":[
            {"kind":"element","tag":"option","props":{"value":{"kind":"literal","value":"ko"}},"children":[{"kind":"text","parts":[{"kind":"literal","value":"한국어"}]}]},
            {"kind":"element","tag":"option","props":{"value":{"kind":"literal","value":"en"},"selected":{"kind":"literal","value":true}},"children":[{"kind":"text","parts":[{"kind":"literal","value":"English"}]}]}
        ]
    });
    assert_eq!(
        selected_option_text(&select),
        Some(Ok("English".to_owned()))
    );
}

#[test]
fn select_value_selects_the_matching_option() {
    let select = json!({
        "kind":"element",
        "tag":"select",
        "props":{"value":{"kind":"literal","value":"en"}},
        "children":[
            {"kind":"element","tag":"option","props":{"value":{"kind":"literal","value":"ko"}},"children":[{"kind":"text","parts":[{"kind":"literal","value":"한국어"}]}]},
            {"kind":"element","tag":"option","props":{"value":{"kind":"literal","value":"en"}},"children":[{"kind":"text","parts":[{"kind":"literal","value":"English"}]}]}
        ]
    });
    assert_eq!(
        selected_option_text(&select),
        Some(Ok("English".to_owned()))
    );
}

#[test]
fn proven_asset_src_resolves_only_inside_the_asset_directory() {
    let dir = std::env::temp_dir().join(format!("dui-gpui-asset-test-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("asset test dir");
    std::fs::write(dir.join("asset-test.png"), b"png").expect("asset bytes");
    let node = json!({
        "kind":"element",
        "tag":"img",
        "props":{"assetSrc":{"kind":"literal","value":"asset-test.png"}}
    });
    let mut render_env = env();
    render_env.asset_dir = Some(dir.clone());
    assert_eq!(
        proven_image_path(&node, &render_env),
        Some(dir.join("asset-test.png"))
    );
    render_env.asset_dir = None;
    assert_eq!(proven_image_path(&node, &render_env), None);
    std::fs::remove_dir_all(&dir).expect("remove the asset test dir");
}

#[test]
fn remote_image_sources_are_not_proven_local_assets() {
    let node = json!({
        "kind":"element",
        "tag":"img",
        "props":{"src":{"kind":"literal","value":"https://example.invalid/image.png"}}
    });
    assert_eq!(proven_image_path(&node, &env()), None);
}
