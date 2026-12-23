//! Capture bounded context: immutable run aggregate, screens, states, cells, edges,
//! runtime evidence, image blobs, and coverage folds.

mod cell;
mod coverage;
mod edge;
mod evidence;
mod run;
mod screen;

pub use cell::{Cell, CellKey, CellStatus, is_uncaptured_reason};
pub use coverage::{CoverageSummary, RunAggregate};
pub use edge::{Edge, EdgeEndpoint, EdgeSource};
pub use evidence::{
    ApiResponseEvidence, ApiResponseProvenance, Evidence, ImageBlob, ResponseBodyDigest,
};
pub use run::{Run, RunEnvironment, RunKind};
pub use screen::{NativeSource, Screen, ScreenOrigin, State};

#[cfg(test)]
mod tests;
