//! Builds the solver tree from the model, with a record for each box.

mod box_frame;
pub(super) mod builder;
mod container;
pub(super) mod element;
mod element_box;
pub(super) mod flow;
mod inline_leaf;
pub(super) mod interactive_area;
pub(super) mod item_context;
pub(super) mod leaf;
pub(super) mod node;
pub(super) mod record;
pub(super) mod root;
pub(super) mod table_role;
mod text_run;
mod trim_lines;
