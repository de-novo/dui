//! Layout reads recorded during one replay, grouped by the evidence that settled them.
use crate::{
    files::bump,
    json::{Json, obj, sorted},
};
use std::collections::BTreeSet;

struct Settled<'a> {
    moved: bool,
    missing: bool,
    evidence: &'a Json,
}

fn settled<'a>(read: &Json, round: &'a Json) -> Settled<'a> {
    let path = &read["xpath"];
    let target = if read.has("settledXpath") {
        &read["settledXpath"]
    } else {
        path
    };
    // xpathAbsentFromSettledModel describes the original path, not a moved node.
    let moved = target.truthy() && target != path;
    let missing =
        target.is_null() || (!moved && read["xpathAbsentFromSettledModel"].bool() == Some(true));
    let evidence = (target.truthy() && !missing)
        .then(|| {
            round["unresolvedMeasurementEvidence"]
                .items()
                .iter()
                .find(|entry| entry["xpath"] == *target)
        })
        .flatten();
    Settled {
        moved,
        missing,
        evidence: evidence.unwrap_or(&Json::Undef),
    }
}

const DELIVERY_LIMITS: [&str; 4] = [
    "delivery-registration-limit",
    "delivery-element-limit",
    "delivery-html-limit",
    "delivery-byte-limit",
];

/// Count registrations, including repeated targets. The proof's own first reason is
/// authoritative. `blockingBoxes` is sorted by reason, not dependency order.
fn pending_resizes(reads: &Json, round: &Json) -> Vec<Json> {
    let mut counts = Vec::new();
    let mut recorded = 0;
    for read in reads["reads"].items() {
        if !read["api"].is("ResizeObserver") || !read["status"].is("unknown") {
            continue;
        }
        recorded += 1;
        let Settled {
            missing, evidence, ..
        } = settled(read, round);
        let pending = read["pendingReason"].str().unwrap_or_default();
        let delivered = read["deliveryTime"].truthy();
        let reason = if missing {
            "missing-target"
        } else if pending == "delivery-invalidated"
            || (delivered && DELIVERY_LIMITS.contains(&pending))
        {
            pending
        } else if delivered {
            "delivery-unproven"
        } else {
            evidence["reasons"][0].str().unwrap_or("geometry-unproven")
        };
        bump(&mut counts, reason);
    }
    let unrecorded = reads["pendingResizes"].count().unwrap_or(0);
    if unrecorded > recorded {
        counts.push(("unrecorded".into(), unrecorded - recorded));
    }
    counts
        .into_iter()
        .map(|(reason, count)| obj! { "reason" => reason, "count" => count })
        .collect()
}

/// A write can follow a read of a node that subsequently moved or vanished. Use evidence
/// from that round only. Precedence is not data-flow attribution.
fn sizing(reads: &Json, round: &Json) -> Json {
    let write = &reads["nonFiniteDimensions"]["writes"][0];
    let index = if write.truthy() {
        &write["precedingNonFiniteRead"]
    } else {
        &reads["nonFiniteAnswers"]["first"]["readIndex"]
    };
    let read = index
        .count()
        .and_then(|index| index.checked_sub(1))
        .map_or(&Json::Undef, |at| &reads["reads"][at as usize]);
    let Settled {
        moved,
        missing,
        evidence,
    } = settled(read, round);
    let mut causes: BTreeSet<&str> = evidence["blockingBoxes"]
        .items()
        .iter()
        .filter_map(|entry| entry["reason"].str())
        .collect();
    if causes.is_empty() {
        causes.extend(evidence["reasons"][0].str());
    }
    let first = if write.truthy() {
        obj! { "property" => &write["property"], "afterRead" => &write["afterRead"] }
    } else {
        Json::Null
    };
    let preceding = if read.truthy() {
        obj! {
            "index" => index,
            "api" => &read["api"],
            "moved" => moved,
            "missingAtSettle" => missing,
        }
    } else {
        Json::Null
    };
    obj! {
        "firstWrite" => first,
        "precedingRead" => preceding,
        "causes" => sorted(causes.into_iter().map(String::from)),
    }
}

pub fn measurement(details: &Json) -> Json {
    let reads = &details["measurementReads"];
    let bridge = &details["layoutBridge"];
    let rounds = bridge["rounds"].items();
    let round = rounds.last().unwrap_or(&Json::Undef);
    let mut out = obj! {
        "reads" => reads["count"].or_null(),
        "nonFinite" => reads["nonFiniteAnswers"]["count"].or_null(),
        "viewportScrollReads" => reads["viewportScrollReads"].or_null(),
        "pending" => reads["pendingResizes"].or_null(),
        "pendingResizeGroups" => pending_resizes(reads, round),
        // Use the selected checkpoint. Samples may end before the first miss, and earlier
        // rounds can contain checks that the final replay resolved.
        "intersections" => reads["intersections"].or_null(),
        "unresolvedScrolls" => reads["unresolvedScrolls"].or_null(),
        "elementScrollMoved" => reads["elementScrollMoved"].or_null(),
        "unresolved" => round["unresolvedMeasurements"].or_null(),
        "sizeOnly" => round["sizeOnlyBoxes"].or_null(),
        "converged" => bridge["converged"].or_null(),
    };
    out.extend(sizing(reads, round));
    let history: Vec<Json> = rounds
        .iter()
        .filter(|round| {
            !round["measurementReads"]["nonFiniteDimensions"]["writes"]
                .items()
                .is_empty()
        })
        .map(|round| {
            let mut entry = obj! { "round" => &round["round"] };
            entry.extend(sizing(&round["measurementReads"], round));
            entry
        })
        .collect();
    out.set("writeHistory", history);
    out
}
