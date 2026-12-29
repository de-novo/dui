use super::*;

#[test]
fn ordered_lists_and_round_robin_shares() -> io::Result<()> {
    let temp = tempfile::tempdir()?;
    let out = temp.path().join("with spaces");
    let names = ["z.json", "a.json", "b.json"].map(String::from);
    for side in ["dui", "chrome"] {
        let list = job_list(&out, side, &names, "390", "844")?;
        let rows = names.each_ref().map(|name| {
            format!(
                "{0}/models/{name}\t{0}/{side}/{name}.png\t390\t844",
                out.display()
            )
        });
        assert_eq!(fs::read_to_string(&list)?, rows.join("\n"));
        let parts = shares(&list, 4)?;
        assert_eq!(parts.len(), 2);
        assert_eq!(
            fs::read_to_string(&parts[0])?,
            format!("{}\n{}", rows[0], rows[2])
        );
        assert_eq!(fs::read_to_string(&parts[1])?, rows[1]);
        assert_eq!(shares(&list, 1)?.len(), 1);
    }
    Ok(())
}

#[test]
fn empty_selection_never_launches() -> io::Result<()> {
    let temp = tempfile::tempdir()?;
    let root = temp.path();
    assert!(draw(root, root, &[], root, "1", "2").is_err());
    assert!(!root.join("dui.tsv").exists());
    Ok(())
}

#[test]
fn pictures_use_selected_browser_and_one_list_argument() {
    let cmd = picture_command(
        Path::new("/repo"),
        Path::new("/out dir/chrome.tsv"),
        Path::new("/my chrome"),
    );
    assert_eq!(cmd.get_program(), "node");
    assert!(cmd.get_args().eq([
        "/repo/adapters/render-web/dist/model-boxes.js",
        "/out dir/chrome.tsv",
        "--pictures"
    ]));
    assert_eq!(
        cmd.get_envs().next(),
        Some(("DUI_CHROME".as_ref(), Some("/my chrome".as_ref())))
    );
}
