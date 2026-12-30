//! The order of the column's cells.
use crate::{Result, cells::Cell};
use std::collections::{HashMap, HashSet};

/// The cells of the next column. Cells the committed column has keep their order, so a change
/// of the model's word lists moves no rows; a new cell follows the one it is derived after.
///
/// A committed cell that the model no longer yields is an error unless `dropped` names it: a
/// lost word list looks the same as a removed value, and only the caller knows which it is.
pub fn column_cells(
    derived: Vec<Cell>,
    committed: &[String],
    dropped: &[String],
) -> Result<Vec<Cell>> {
    let yielded: HashSet<&str> = derived.iter().map(|cell| cell.id.as_str()).collect();
    let gone: Vec<&String> = committed
        .iter()
        .filter(|id| !yielded.contains(id.as_str()))
        .collect();
    let unnamed: Vec<&str> = gone
        .iter()
        .filter(|id| !dropped.contains(id))
        .map(|id| id.as_str())
        .collect();
    if !unnamed.is_empty() {
        return Err(format!(
            "{} cells of the committed column are no longer derived; name each with --drop <cell> \
             if the model lost it on purpose:\n{}",
            unnamed.len(),
            unnamed.join("\n")
        )
        .into());
    }
    let kept: Vec<&str> = dropped
        .iter()
        .filter(|id| !gone.contains(id))
        .map(String::as_str)
        .collect();
    if !kept.is_empty() {
        return Err(format!("--drop names cells that did not go: {}", kept.join(", ")).into());
    }

    let known: HashSet<&str> = committed.iter().map(String::as_str).collect();
    // The new cells that follow each derived one, in their order.
    let mut first = Vec::new();
    let mut after: HashMap<String, Vec<Cell>> = HashMap::new();
    let mut old: HashMap<String, Cell> = HashMap::new();
    let mut leader: Option<String> = None;
    for cell in derived {
        if known.contains(cell.id.as_str()) {
            leader = Some(cell.id.clone());
            old.insert(cell.id.clone(), cell);
        } else if let Some(leader) = &leader {
            after.entry(leader.clone()).or_default().push(cell);
        } else {
            first.push(cell);
        }
    }
    let mut cells = first;
    for id in committed {
        cells.extend(old.remove(id));
        cells.extend(after.remove(id).unwrap_or_default());
    }
    Ok(cells)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn order(derived: &[&str], committed: &[&str], dropped: &[&str]) -> Result<Vec<String>> {
        let own = |ids: &[&str]| ids.iter().map(|id| (*id).to_owned()).collect::<Vec<_>>();
        let derived = own(derived).into_iter().map(Cell::named).collect();
        Ok(column_cells(derived, &own(committed), &own(dropped))?
            .into_iter()
            .map(|cell| cell.id)
            .collect())
    }

    #[test]
    fn a_committed_cell_that_is_no_longer_derived_fails_unless_it_is_named() {
        let committed = ["style.float=left", "style.float=right"];
        let error = order(&["style.float=left"], &committed, &[])
            .expect_err("a lost cell is an error")
            .to_string();
        assert!(error.starts_with("1 cells ") && error.ends_with("\nstyle.float=right"));
        assert_eq!(
            order(&["style.float=left"], &committed, &["style.float=right"]).expect("it is named"),
            ["style.float=left"]
        );
    }

    #[test]
    fn naming_a_cell_that_did_not_go_is_an_error() {
        let error = order(
            &["style.float=left"],
            &["style.float=left"],
            &["style.float=left"],
        )
        .expect_err("the cell is still derived");
        assert!(error.to_string().ends_with("did not go: style.float=left"));
    }

    #[test]
    fn committed_cells_keep_their_order_and_a_new_one_follows_the_one_it_is_derived_after() {
        let derived = [
            "style.a=1",
            "style.a=new",
            "style.a=newer",
            "style.a=2",
            "style.b=1",
        ];
        let committed = ["style.a=2", "style.a=1", "style.b=1"];
        assert_eq!(
            order(&derived, &committed, &[]).expect("nothing is lost"),
            [
                "style.a=2",
                "style.a=1",
                "style.a=new",
                "style.a=newer",
                "style.b=1"
            ]
        );
        assert_eq!(
            order(&["style.new", "style.a=1"], &["style.a=1"], &[]).expect("nothing is lost"),
            ["style.new", "style.a=1"]
        );
    }
}
