//! Ranks stylesheets by the order edges the build proves.

use super::OrderedBuiltCss;
use std::{
    collections::{BTreeMap, BTreeSet},
    path::PathBuf,
};

struct UnionFind {
    parent: Vec<usize>,
}

impl UnionFind {
    fn new(size: usize) -> Self {
        Self {
            parent: (0..size).collect(),
        }
    }
    fn find(&mut self, index: usize) -> usize {
        if self.parent[index] != index {
            let root = self.find(self.parent[index]);
            self.parent[index] = root;
        }
        self.parent[index]
    }
    fn union(&mut self, a: usize, b: usize) {
        let a = self.find(a);
        let b = self.find(b);
        if a != b {
            self.parent[b] = a;
        }
    }
}

pub(crate) fn add_chain(edges: &mut BTreeSet<(usize, usize)>, chain: &[usize]) {
    for pair in chain.windows(2) {
        if pair[0] != pair[1] {
            edges.insert((pair[0], pair[1]));
        }
    }
}

/// Whether the edges lead from one file to another.
fn reaches(edges: &BTreeSet<(usize, usize)>, from: usize, to: usize) -> bool {
    let mut pending = vec![from];
    let mut seen = BTreeSet::from([from]);
    while let Some(current) = pending.pop() {
        if current == to {
            return true;
        }
        for (_, after) in edges.iter().filter(|(before, _)| *before == current) {
            if seen.insert(*after) {
                pending.push(*after);
            }
        }
    }
    false
}

/// The files by group: two files share one when the edges prove no order between them.
fn unordered_groups(
    count: usize,
    retained: &BTreeSet<usize>,
    edges: &BTreeSet<(usize, usize)>,
) -> BTreeMap<usize, Vec<usize>> {
    let mut union = UnionFind::new(count);
    for &a in retained {
        for &b in retained.range((a + 1)..) {
            if reaches(edges, a, b) == reaches(edges, b, a) {
                union.union(a, b);
            }
        }
    }
    let mut groups = BTreeMap::new();
    for &index in retained {
        groups
            .entry(union.find(index))
            .or_insert_with(Vec::new)
            .push(index);
    }
    groups
}

/// The rank of every group: one more than the last group that must come before it.
fn group_ranks(keys: &[usize], edges: &BTreeSet<(usize, usize)>) -> BTreeMap<usize, u32> {
    let mut indegree: BTreeMap<usize, usize> = keys.iter().map(|key| (*key, 0)).collect();
    for (_, after) in edges {
        *indegree.entry(*after).or_default() += 1;
    }
    let mut ready: Vec<usize> = keys
        .iter()
        .copied()
        .filter(|key| indegree.get(key).copied().unwrap_or(0) == 0)
        .collect();
    ready.sort();
    let mut ranks = BTreeMap::new();
    let mut rank = 0u32;
    while !ready.is_empty() {
        let mut next = Vec::new();
        for key in ready {
            ranks.insert(key, rank);
            for (_, after) in edges.iter().filter(|(before, _)| *before == key) {
                let degree = indegree.entry(*after).or_default();
                *degree = degree.saturating_sub(1);
                if *degree == 0 {
                    next.push(*after);
                }
            }
        }
        next.sort();
        next.dedup();
        ready = next;
        rank += 1;
    }
    if ranks.len() != keys.len() {
        // A residual cycle is contradictory evidence. Keep every group at one rank so the
        // cascade cannot use it to choose a winner.
        return keys.iter().map(|key| (*key, 0)).collect();
    }
    ranks
}

/// Rank only selected artifacts. Unrelated inventory entries must not join otherwise
/// ordered groups through a pair of incomparable edges.
pub(crate) fn order_files(
    relative: &[PathBuf],
    retained: &BTreeSet<usize>,
    edges: BTreeSet<(usize, usize)>,
) -> Vec<OrderedBuiltCss> {
    let groups = unordered_groups(relative.len(), retained, &edges);
    let group_of: BTreeMap<usize, usize> = groups
        .iter()
        .flat_map(|(root, members)| members.iter().map(move |index| (*index, *root)))
        .collect();
    let group_edges: BTreeSet<(usize, usize)> = edges
        .iter()
        .map(|(before, after)| (group_of[before], group_of[after]))
        .filter(|(before, after)| before != after)
        .collect();
    let group_keys: Vec<usize> = groups.keys().copied().collect();
    let ranks = group_ranks(&group_keys, &group_edges);
    let mut rank_counts = BTreeMap::<u32, usize>::new();
    for order_group in ranks.values() {
        *rank_counts.entry(*order_group).or_default() += 1;
    }
    let mut files: Vec<OrderedBuiltCss> = retained
        .iter()
        .map(|&index| {
            let key = group_of[&index];
            let order_group = ranks.get(&key).copied().unwrap_or(0);
            let tied = groups.get(&key).is_some_and(|members| members.len() > 1)
                || rank_counts.get(&order_group).copied().unwrap_or(0) > 1;
            OrderedBuiltCss {
                path: relative[index].clone(),
                order_group,
                order_tied: tied,
            }
        })
        .collect();
    files.sort_by(|a, b| {
        a.order_group
            .cmp(&b.order_group)
            .then_with(|| a.path.cmp(&b.path))
    });
    files
}
