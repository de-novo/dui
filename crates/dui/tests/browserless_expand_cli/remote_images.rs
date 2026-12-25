//! Pictures an executed page loads from another origin.

use crate::expanded::{expanded_root, find_element_by_tag};
use crate::fixture::write_fixture;
use crate::remote_fixture::{run_expand_offline_with_home, seed_remote_cache};
use std::fs;

/// The address has no file extension, as image services write it.
const PHOTO: &str = "https://images.example.test/photo-1?w=900&q=80";

#[test]
fn an_image_of_another_origin_keeps_the_bytes_the_execution_read() {
    let directory = tempfile::tempdir().expect("tempdir");
    let script = r#"
const main = document.createElement('main');
main.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
const photo = document.createElement('img');
photo.setAttribute('src', '__PHOTO__');
photo.setAttribute('alt', 'photo');
main.appendChild(photo);
document.body.appendChild(main);
"#;
    write_fixture(directory.path(), &script.replace("__PHOTO__", PHOTO));
    let cache = directory.path().join("remote-cache");
    // A 3x2 GIF header under a wrong content type: a browser goes by the bytes.
    let bytes = b"GIF89a\x03\x00\x02\x00\x00\x00\x00;";
    let sha256 = seed_remote_cache(&cache, PHOTO, "image/jpeg", bytes);
    let home = directory.path().join("home");
    fs::create_dir_all(&home).expect("isolated home");
    let out = directory.path().join("remote-image.json");
    let (response, stderr) =
        run_expand_offline_with_home(directory.path(), &out, &cache, &home, &[]);
    assert_eq!(response["status"], "ok", "{stderr} {response}");

    let root = expanded_root(&out, "src/routes/login.tsx#LoginCard");
    let image = find_element_by_tag(&root, "img").expect("executed image");
    let props = &image["props"];
    assert_eq!(props["data-dui-image-url"]["value"], PHOTO, "{image}");
    assert_eq!(
        props["assetSrc"]["value"],
        format!("asset-{sha256}.gif"),
        "{image}"
    );
    assert_eq!(props["intrinsicWidth"]["value"], 3, "{image}");
    assert_eq!(
        fs::read(out.with_file_name(format!("asset-{sha256}.gif"))).expect("asset"),
        bytes
    );
}
