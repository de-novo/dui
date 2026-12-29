//! A source location is a candidate, even if it has no executing host.
//! Keep references to the versioned model instead of copying input values,
//! expressions or making a claim about which branch ran.
use super::Candidate;
use crate::source_model::{Component, Node};

pub fn candidates(components: &[Component], component: &str) -> Vec<Candidate> {
    let mut result = Vec::new();
    for (index, item) in components
        .iter()
        .enumerate()
        .filter(|(_, c)| c.id == component)
    {
        let path = format!("/components/{index}");
        for (slot, value) in item.slots.iter().enumerate() {
            result.push(Candidate {
                description: value.name.clone(),
                origin: format!("{path}/slots/{slot}"),
            });
        }
        branches(&item.root, &format!("{path}/root"), &mut result);
    }
    result
}

fn branches(node: &Node, path: &str, result: &mut Vec<Candidate>) {
    if let Node::Branch(branch) = node {
        for (index, arm) in branch.arms.iter().enumerate() {
            let arm_path = format!("{path}/arms/{index}");
            result.push(Candidate {
                description: format!("{} arm {index}", branch.id),
                origin: arm_path.clone(),
            });
            for (child, node) in arm.children.iter().enumerate() {
                branches(node, &format!("{arm_path}/children/{child}"), result);
            }
        }
    } else {
        for (index, child) in node.children().into_iter().enumerate() {
            branches(child, &format!("{path}/children/{index}"), result);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::source_model::{
        Arm, Branch, Expr, Location, Match, Origin, Slot, SlotKind, TypeRef,
    };
    use serde_json::json;

    #[test]
    fn slots_and_nested_arms_resolve_in_the_source_even_without_a_worker() {
        let location = Location {
            file: "page".into(),
            line: 1,
            column: 1,
            start: 0,
            end: 1,
        };
        let branch = |id: &str, children| {
            Node::Branch(Branch {
                id: id.into(),
                on: Expr::Slot {
                    slot: "ready".into(),
                    path: vec![],
                },
                arms: vec![
                    Arm {
                        when: Match::Truthy(true),
                        children,
                    },
                    Arm {
                        when: Match::Otherwise,
                        children: vec![],
                    },
                ],
                location: location.clone(),
            })
        };
        let page = Component {
            id: "page".into(),
            name: "Page".into(),
            location: location.clone(),
            slots: vec![Slot {
                id: "ready".into(),
                name: "ready".into(),
                kind: SlotKind::Local,
                ty: TypeRef::Boolean,
                optional: false,
                initial: None,
                first_visit: None,
                measurement: None,
                source: None,
                origin: Origin::Syntax,
                location: location.clone(),
            }],
            root: branch("outer", vec![branch("inner", vec![])]),
        };
        let components = [page];
        let model = json!({"components": components});
        assert!(candidates(&components, "elsewhere").is_empty());
        let cases = candidates(&components, "page");
        let graph = super::super::project("revision", &cases, &[]).expect("source only");
        assert!(graph.configurations.is_empty());
        assert!(graph.edges.is_empty());
        assert_eq!(graph.candidates.len(), 5);
        for item in &cases {
            assert!(model.pointer(&item.origin).is_some(), "{item:?}");
        }
        assert_eq!(
            cases[2].origin,
            "/components/0/root/arms/0/children/0/arms/0"
        );
        assert_eq!(cases[4].origin, "/components/0/root/arms/1");
    }
}
