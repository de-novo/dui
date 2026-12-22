//! Checks a shadow root and its projection.

use super::check::Check;
use super::scope::Scope;
use crate::source_model::shadow::{
    ShadowAssignedNode, ShadowAssignedNodeKind, ShadowRootMode, ShadowRootOmission,
    ShadowRootProjection, ShadowSlot, ShadowSlotAssignment, ShadowStyleSheet, ShadowStyleSheetKind,
    ShadowStyleSheetStatus,
};
use crate::source_model::tree::{Node, ShadowRoot};
use std::collections::{BTreeSet, HashMap};

impl<'a> Check<'a> {
    /// Nodes in one shadow tree, following ordinary parent/child edges inside that tree.
    /// A nested host's own `shadowRoot` is a different tree and is deliberately not entered.
    fn shadow_tree_node<'m>(node: &'m Node, out: &mut Vec<&'m Node>) {
        out.push(node);
        for child in node.children() {
            Self::shadow_tree_node(child, out);
        }
    }

    fn shadow_tree_nodes<'m>(nodes: &'m [Node], out: &mut Vec<&'m Node>) {
        for node in nodes {
            Self::shadow_tree_node(node, out);
        }
    }

    pub(super) fn shadow_root(
        &mut self,
        pointer: &str,
        shadow_root: &'a ShadowRoot,
        light_children: &'a [Node],
        scope: &Scope<'a>,
    ) {
        if shadow_root.version != 1 {
            self.error(
                format!("{pointer}/version"),
                format!(
                    "unsupported shadow root evidence version {}",
                    shadow_root.version
                ),
            );
        }
        if let Some(reason) = &shadow_root.reason {
            self.non_empty(format!("{pointer}/reason"), reason);
            if reason.len() > 512 || reason.contains('\0') {
                self.error(format!("{pointer}/reason"), "invalid omission reason");
            }
        }
        let represented = shadow_root.projection != ShadowRootProjection::Omitted;
        self.shadow_root_omission(pointer, shadow_root);
        if represented != shadow_root.children.is_some() {
            self.error(
                format!("{pointer}/children"),
                if represented {
                    "represented shadow content requires a children list, even when empty"
                } else {
                    "omitted shadow content must not include children"
                },
            );
        }
        if represented {
            if shadow_root.slots.is_none() || shadow_root.style_sheets.is_none() {
                self.error(
                    pointer,
                    "represented shadow content requires slot and stylesheet lists, even when empty",
                );
            }
        } else if shadow_root.slots.is_some() || shadow_root.style_sheets.is_some() {
            self.error(
                pointer,
                "omitted shadow content must not include slot or stylesheet details",
            );
        }

        let mut tree_nodes = Vec::new();
        if let Some(children) = &shadow_root.children {
            Self::shadow_tree_nodes(children, &mut tree_nodes);
        }
        for node in &tree_nodes {
            if !matches!(node, Node::Element(_) | Node::Text(_)) {
                self.error(
                    format!("{pointer}/children"),
                    "represented shadow trees contain only concrete element and text evidence",
                );
                break;
            }
        }
        let tree_by_id: HashMap<&str, &Node> =
            tree_nodes.iter().map(|node| (node.id(), *node)).collect();

        if let Some(slots) = &shadow_root.slots {
            self.shadow_slots(
                &format!("{pointer}/slots"),
                slots,
                light_children,
                &tree_by_id,
            );
        }

        if let Some(sheets) = &shadow_root.style_sheets {
            self.shadow_sheets(&format!("{pointer}/styleSheets"), sheets, &tree_by_id);
        }

        self.shadow_root_projection(pointer, shadow_root, &tree_nodes);

        if let Some(children) = &shadow_root.children {
            self.children(&format!("{pointer}/children"), children, scope);
        }
    }

    fn shadow_slots(
        &mut self,
        pointer: &str,
        slots: &'a [ShadowSlot],
        light_children: &[Node],
        tree_by_id: &HashMap<&str, &Node>,
    ) {
        let light_by_id: HashMap<&str, &Node> = light_children
            .iter()
            .map(|node| (node.id(), node))
            .collect();
        let mut assigned_once = BTreeSet::new();
        let mut slot_ids = BTreeSet::new();
        for (slot_index, slot) in slots.iter().enumerate() {
            let slot_pointer = format!("{pointer}/{slot_index}");
            self.non_empty(format!("{slot_pointer}/slot"), &slot.slot);
            if !slot_ids.insert(slot.slot.as_str()) {
                self.error(
                    format!("{slot_pointer}/slot"),
                    format!("duplicate slot record {:?}", slot.slot),
                );
            }
            match tree_by_id.get(slot.slot.as_str()) {
                Some(Node::Element(element)) if element.tag == "slot" => {}
                Some(_) => self.error(
                    format!("{slot_pointer}/slot"),
                    "slot record must reference a slot element in this shadow tree",
                ),
                None => self.error(
                    format!("{slot_pointer}/slot"),
                    format!("missing slot element {:?}", slot.slot),
                ),
            }
            for (assigned_index, assigned) in slot.assigned.iter().enumerate() {
                self.assigned_node(
                    &format!("{slot_pointer}/assigned/{assigned_index}"),
                    assigned,
                    &light_by_id,
                    &mut assigned_once,
                );
            }
        }
    }

    fn shadow_sheets(
        &mut self,
        pointer: &str,
        sheets: &[ShadowStyleSheet],
        tree_by_id: &HashMap<&str, &Node>,
    ) {
        let mut adopted_seen = false;
        for (sheet_index, sheet) in sheets.iter().enumerate() {
            let sheet_pointer = format!("{pointer}/{sheet_index}");
            if sheet.kind == ShadowStyleSheetKind::Adopted {
                adopted_seen = true;
                if sheet.owner.is_some() {
                    self.error(
                        format!("{sheet_pointer}/owner"),
                        "an adopted stylesheet has no owner element",
                    );
                }
            } else {
                if adopted_seen {
                    self.error(
                        format!("{sheet_pointer}/kind"),
                        "tree-order style sheets must precede adopted sheets",
                    );
                }
                self.shadow_sheet_owner(&format!("{sheet_pointer}/owner"), sheet, tree_by_id);
            }
            self.shadow_sheet_content(&sheet_pointer, sheet);
        }
    }

    /// A root is either represented or omitted for the cause its mode allows.
    fn shadow_root_omission(&mut self, pointer: &str, shadow_root: &ShadowRoot) {
        match (
            shadow_root.mode,
            shadow_root.projection,
            shadow_root.omitted_cause,
        ) {
            (
                ShadowRootMode::Closed,
                ShadowRootProjection::Omitted,
                Some(ShadowRootOmission::Closed),
            ) => {}
            (ShadowRootMode::Closed, _, _) => {
                self.error(
                    format!("{pointer}/projection"),
                    "a closed shadow root must be omitted with cause `closed`",
                );
            }
            (
                ShadowRootMode::Open,
                ShadowRootProjection::Omitted,
                Some(ShadowRootOmission::Truncated | ShadowRootOmission::Unsupported),
            ) => {}
            (ShadowRootMode::Open, ShadowRootProjection::Omitted, _) => {
                self.error(
                    format!("{pointer}/omittedCause"),
                    "an omitted open shadow root requires cause `truncated` or `unsupported`",
                );
            }
            (ShadowRootMode::Open, _, Some(_)) => {
                self.error(
                    format!("{pointer}/omittedCause"),
                    "omittedCause is only valid for omitted shadow content",
                );
            }
            (ShadowRootMode::Open, _, None) => {}
        }
    }

    fn assigned_node(
        &mut self,
        assigned_pointer: &str,
        assigned: &'a ShadowAssignedNode,
        light_by_id: &HashMap<&str, &Node>,
        assigned_once: &mut BTreeSet<&'a str>,
    ) {
        match (&assigned.kind, &assigned.node) {
            (ShadowAssignedNodeKind::Element, None) => {
                self.error(
                    format!("{assigned_pointer}/node"),
                    "an assigned element requires a node reference",
                );
            }
            (_, Some(node_id)) => {
                self.non_empty(format!("{assigned_pointer}/node"), node_id);
                if !assigned_once.insert(node_id.as_str()) {
                    self.error(
                        format!("{assigned_pointer}/node"),
                        format!("slottable {node_id:?} is assigned more than once"),
                    );
                }
                match light_by_id.get(node_id.as_str()) {
                    Some(Node::Element(_)) if assigned.kind == ShadowAssignedNodeKind::Element => {}
                    Some(Node::Text(_)) if assigned.kind == ShadowAssignedNodeKind::Text => {}
                    Some(_) => self.error(
                        format!("{assigned_pointer}/node"),
                        "assigned node kind does not match the host's light child",
                    ),
                    None => self.error(
                        format!("{assigned_pointer}/node"),
                        format!("missing direct light child {node_id:?}"),
                    ),
                }
            }
            (ShadowAssignedNodeKind::Text, None) => {}
        }
    }

    fn shadow_sheet_content(&mut self, sheet_pointer: &str, sheet: &ShadowStyleSheet) {
        if sheet.kind != ShadowStyleSheetKind::Link && sheet.href.is_some() {
            self.error(
                format!("{sheet_pointer}/href"),
                "only a link stylesheet may carry href",
            );
        }
        if let Some(href) = &sheet.href {
            self.non_empty(format!("{sheet_pointer}/href"), href);
        }
        if let Some(media) = &sheet.media
            && media.contains('\0')
        {
            self.error(format!("{sheet_pointer}/media"), "invalid media text");
        }
        match sheet.status {
            ShadowStyleSheetStatus::Readable => {
                if sheet.css_text.is_none() {
                    self.error(
                        format!("{sheet_pointer}/cssText"),
                        "a readable stylesheet requires cssText, even when empty",
                    );
                }
            }
            ShadowStyleSheetStatus::Failed | ShadowStyleSheetStatus::Unreadable => {
                if sheet.css_text.is_some() {
                    self.error(
                        format!("{sheet_pointer}/cssText"),
                        "failed or unreadable stylesheet evidence must not include cssText",
                    );
                }
                if sheet.reason.as_deref().is_none_or(str::is_empty) {
                    self.error(
                        format!("{sheet_pointer}/reason"),
                        "failed or unreadable stylesheet evidence requires a reason",
                    );
                }
            }
        }
        if let Some(css) = &sheet.css_text
            && (css.len() > 1_048_576 || css.contains('\0'))
        {
            self.error(
                format!("{sheet_pointer}/cssText"),
                "invalid bounded CSS text",
            );
        }
        if let Some(reason) = &sheet.reason {
            self.non_empty(format!("{sheet_pointer}/reason"), reason);
            if reason.len() > 512 || reason.contains('\0') {
                self.error(
                    format!("{sheet_pointer}/reason"),
                    "invalid stylesheet reason",
                );
            }
        }
    }

    fn shadow_sheet_owner(
        &mut self,
        pointer: &str,
        sheet: &ShadowStyleSheet,
        tree_by_id: &HashMap<&str, &Node>,
    ) {
        if let Some(owner) = &sheet.owner {
            self.non_empty(pointer, owner);
            let expected = if sheet.kind == ShadowStyleSheetKind::Style {
                "style"
            } else {
                "link"
            };
            match tree_by_id.get(owner.as_str()) {
                Some(Node::Element(element)) if element.tag == expected => {}
                Some(_) => self.error(
                    pointer,
                    format!("stylesheet owner must be a {expected} element in this shadow tree"),
                ),
                None => self.error(pointer, format!("missing stylesheet owner {owner:?}")),
            }
        } else {
            self.error(pointer, "a style or link sheet requires its owner element");
        }
    }

    /// Projections are extraction-time proofs. Validate their structural invariants that
    /// are independent of any renderer: the default-slot projection is exactly one empty
    /// default slot with no scoped sheets, and the empty-live-region projection has no
    /// distribution or scoped-sheet evidence.
    fn shadow_root_projection(
        &mut self,
        pointer: &str,
        shadow_root: &ShadowRoot,
        tree_nodes: &[&Node],
    ) {
        if shadow_root.projection == ShadowRootProjection::DefaultSlot {
            let slot_elements: Vec<&Node> = tree_nodes
                .iter()
                .copied()
                .filter(|node| matches!(node, Node::Element(element) if element.tag == "slot"))
                .collect();
            let nested_hosts = tree_nodes.iter().any(
                |node| matches!(node, Node::Element(element) if element.shadow_root.is_some()),
            );
            if slot_elements.len() != 1
                || nested_hosts
                || shadow_root
                    .style_sheets
                    .as_ref()
                    .is_some_and(|sheets| !sheets.is_empty())
                || shadow_root.slots.as_ref().is_none_or(|slots| {
                    slots.len() != 1
                        || !slots[0].name.is_empty()
                        || slots[0].slot != slot_elements[0].id()
                })
            {
                self.error(
                    format!("{pointer}/projection"),
                    "default-slot projection requires exactly one empty default slot, no nested hosts and no scoped sheets",
                );
            }
        }
        if shadow_root.projection == ShadowRootProjection::EmptyLiveRegion
            && (shadow_root
                .slots
                .as_ref()
                .is_some_and(|slots| !slots.is_empty())
                || shadow_root
                    .style_sheets
                    .as_ref()
                    .is_some_and(|sheets| !sheets.is_empty()))
        {
            self.error(
                format!("{pointer}/projection"),
                "empty-live-region projection cannot carry slot or scoped-sheet evidence",
            );
        }
        if shadow_root.slot_assignment == ShadowSlotAssignment::Manual
            && shadow_root.projection == ShadowRootProjection::DefaultSlot
        {
            self.error(
                format!("{pointer}/slotAssignment"),
                "the exact default-slot projection is defined for named assignment",
            );
        }
    }
}
