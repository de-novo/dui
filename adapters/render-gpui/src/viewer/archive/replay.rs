//! Read the same versioned visit archive on desktop and WebAssembly.
//! The host already restored every visit. A selection never runs the page.
use super::Archive;
use dui_core::state_machine::viewer::{DeliverySummary, GraphView, ReplayArchive, SourceProof};
use serde_json::Value;

pub(in crate::viewer) struct Replay {
    pub graph: GraphView,
    pub deliveries: Vec<Option<DeliverySummary>>,
    pub source: SourceProof,
    pub excerpt: Option<String>,
    pub source_open: bool,
    pub selected: usize,
}

impl Archive {
    pub fn is_replay(&self) -> bool {
        self.replay.is_some()
    }

    pub(in crate::viewer) fn from_replay(index: Value) -> Result<Self, String> {
        let data = ReplayArchive::open(index)?;
        let deliveries = data.deliveries();
        let [width, height] = data.viewport;
        let mut archive = Archive {
            active_viewport: Some((width, height)),
            ..Self::default()
        };
        let position = |addr: &_| {
            data.graph
                .configurations
                .iter()
                .position(|v| &v.id == addr)
                .ok_or("Missing recorded visit")
        };
        let initial = position(&data.graph.visit(&data.initial)?.id)?;
        for preview in data.previews {
            let mut visit = Self::read(&preview.model.to_string())?;
            let mut card = visit
                .cards
                .drain(..)
                .find(|c| c.component["id"] == data.graph.component)
                .ok_or("Missing replay screen")?;
            let id = preview.address;
            card.id = format!("visit:{}:{}", id.replay, id.visit);
            card.name = format!("{} · Visit {}", id.replay, id.visit);
            archive.cards.push(card);
        }
        for edge in &data.graph.transitions {
            archive
                .edges
                .push((position(&edge.from)?, position(&edge.to)?));
        }
        archive.replay = Some(Replay {
            graph: data.graph,
            deliveries,
            source: data.source,
            excerpt: data.source_excerpt,
            source_open: false,
            selected: initial,
        });
        Ok(archive)
    }
}
