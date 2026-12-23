//! Style properties dui-layout applies when it places boxes. The painter reads only the
//! placed tree, so it draws them by drawing the boxes where layout put them; what layout
//! cannot place it reports on the box.

pub(super) const PROPERTIES: &[&str] = &[
    // dui-layout sizes contained boxes and reports the containment it cannot lay out.
    "containment",
    // dui-layout trims the margins; the painter draws the boxes where they are.
    "marginTrim",
    // dui-layout marks the boxes their placement hides; the painted tree leaves them out.
    "placementVisibility",
    // dui-layout extends the boxes into the safe area; the painter draws them there.
    "safeAreaInsets",
    // dui-layout solves the edge constraints and gives the boxes their frames.
    "edgeConstraint",
    // dui-layout places a native popup on its side of the anchor.
    "anchorPlacement",
    // dui-layout decides the popover arrow and the painter fills it.
    "popoverArrowEdge",
    // dui-layout ends the lines of a wrapping container after the most items.
    "maxItemsPerLine",
    // dui-layout keeps the first fitting child and hides the others.
    "fittingAlternative",
    // dui-layout aligns the box by its alignment rectangle and the frame reaches past it.
    "opticalInsetTop",
    "opticalInsetBottom",
    "opticalInsetStart",
    "opticalInsetEnd",
    // dui-layout marks the boxes and the painter puts their edges on device pixels.
    "pixelSnapping",
    // dui-layout places bar items in their slots and reports those it cannot show.
    "slotPlacement",
    // dui-layout places the classic scroll indicators and the painter fills them.
    "scrollbarPlacement",
    "scrollbarInsetTop",
    "scrollbarInsetBottom",
    "scrollbarInsetStart",
    "scrollbarInsetEnd",
    "scrollbarColor",
    "scrollbarWidth",
    // dui-layout wraps a wheel's rows around its cylinder and enlarges the row under its
    // lens; the painter draws them through their transforms.
    "wheelCurvature",
    "lensMagnification",
    // dui-layout moves the box along its container's depth.
    "depthAlignment",
    // dui-layout adds the copies and their steps; the painter tints each copy.
    "repeatedCopies",
    "repeatedCopyOffsetX",
    "repeatedCopyOffsetY",
    "repeatedCopyScale",
    "repeatedCopyTurn",
    "repeatedCopyRedStep",
    "repeatedCopyGreenStep",
    "repeatedCopyBlueStep",
    "repeatedCopyOpacityStep",
    "repeatedCopyColor",
    // dui-layout grows the frame to the minimum interactive size and centers the control.
    "minInteractiveSize",
];

#[cfg(test)]
mod tests {
    use super::PROPERTIES;

    #[test]
    fn each_property_is_listed_once_and_painted() {
        let values = std::collections::BTreeMap::new();
        for (index, property) in PROPERTIES.iter().enumerate() {
            assert!(!PROPERTIES[..index].contains(property), "{property} twice");
            assert!(
                super::super::paints_property(&values, property),
                "{property}"
            );
        }
    }
}
