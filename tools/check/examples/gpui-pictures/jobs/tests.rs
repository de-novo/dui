use super::*;

#[test]
fn round_robin_shares() -> io::Result<()> {
    let temp = tempfile::tempdir()?;
    let list = temp.path().join("dui.tsv");
    fs::write(&list, "z\na\nb")?;
    let parts = shares(&list, 4)?;
    assert_eq!(parts.len(), 2);
    assert_eq!(fs::read_to_string(&parts[0])?, "z\nb");
    assert_eq!(fs::read_to_string(&parts[1])?, "a");
    assert_eq!(shares(&list, 1)?.len(), 1);
    Ok(())
}
