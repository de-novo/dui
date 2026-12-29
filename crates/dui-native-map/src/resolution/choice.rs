//! Return a truth table and the conditions that actually change the answer.
//! Only those conditions may require an environment lookup.
use super::*;
pub(super) fn appearance(v: &F) -> Option<F> {
    let mut table = vec![];
    for bits in 0..8usize {
        let mut key = bits;
        while v.items().get(key)? == &F::Null {
            key &= key.checked_sub(1)?;
        }
        table.push(key);
    }
    let depends = [4, 2, 1]
        .map(|mask| F::Bool((0..8).any(|i| v.items()[table[i]] != v.items()[table[i ^ mask]])));
    Some(F::object([
        ("depends", F::List(depends.to_vec())),
        (
            "members",
            F::List(table.into_iter().map(pos).collect::<Option<_>>()?),
        ),
    ]))
}
