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

/// Rank only selected artifacts. Unrelated inventory entries must not join otherwise
/// ordered groups through a pair of incomparable edges.
pub(crate) fn order_files(
    relative: &[PathBuf],
    retained: &BTreeSet<usize>,
    edges: BTreeSet<(usize, usize)>,
) -> Vec<OrderedBuiltCss> {
    let count = relative.len();
    let reaches = |from: usize, to: usize| {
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
    };
    let mut union = UnionFind::new(count);
    for &a in retained {
        for &b in retained.range((a + 1)..) {
            let forward = reaches(a, b);
            let backward = reaches(b, a);
            if forward == backward {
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
    let group_of: BTreeMap<usize, usize> = groups
        .iter()
        .flat_map(|(root, members)| members.iter().map(move |index| (*index, *root)))
        .collect();
    let mut group_edges = BTreeSet::new();
    for (before, after) in edges {
        let before = group_of[&before];
        let after = group_of[&after];
        if before != after {
            group_edges.insert((before, after));
        }
    }
    let group_keys: Vec<usize> = groups.keys().copied().collect();
    let mut indegree: BTreeMap<usize, usize> = group_keys.iter().map(|key| (*key, 0)).collect();
    for (_, after) in &group_edges {
        *indegree.entry(*after).or_default() += 1;
    }
    let mut ready: Vec<usize> = group_keys
        .iter()
        .copied()
        .filter(|key| indegree.get(key).copied().unwrap_or(0) == 0)
        .collect();
    ready.sort();
    let mut ranks = BTreeMap::new();
    let mut rank = 0u32;
    let mut seen = 0usize;
    while !ready.is_empty() {
        let mut next = Vec::new();
        for key in ready {
            ranks.insert(key, rank);
            seen += 1;
            for (_, after) in group_edges.iter().filter(|(before, _)| *before == key) {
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
    if seen != group_keys.len() {
        // A residual cycle is contradictory evidence. Keep every group at one rank so the
        // cascade cannot use it to choose a winner.
        for key in group_keys {
            ranks.insert(key, 0);
        }
    }

    let mut rank_counts = BTreeMap::<u32, usize>::new();
    for order_group in ranks.values() {
        *rank_counts.entry(*order_group).or_default() += 1;
    }
    let mut files: Vec<OrderedBuiltCss> = retained
        .iter()
        .map(|&index| {
            let path = &relative[index];
            let key = group_of[&index];
            let order_group = ranks.get(&key).copied().unwrap_or(0);
            let tied = groups.get(&key).is_some_and(|members| members.len() > 1)
                || rank_counts.get(&order_group).copied().unwrap_or(0) > 1;
            OrderedBuiltCss {
                path: path.clone(),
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
