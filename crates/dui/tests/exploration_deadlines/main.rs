//! Cargo runs this target separately from the rest of the CLI suite.
//! Both multi-path cases use the real 30-second deadline. Let one complete
//! before starting the other, even when libtest has several worker threads.
#[path = "../browserless_expand_cli/exploration/app.rs"]
mod app;
#[path = "../browserless_expand_cli/exploration/choice_fixture.rs"]
mod choice_fixture;
#[path = "../browserless_expand_cli/report_text.rs"]
mod expanded;
mod exploration;
