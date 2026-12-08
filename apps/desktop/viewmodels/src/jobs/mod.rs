//! Work that takes time, as jobs the views run off the UI thread: opening a table, a statistic
//! and a pipeline. Each is made on the UI thread from the view-model's state (cheap: it names the
//! table file, the op and its parameters), runs anywhere ([`Send`], blocking), and its outcome is
//! taken back on the UI thread ([`AppViewModel::take_open`], [`AppViewModel::take_runs`]).
//!
//! Statistics and pipelines run through garnish's runtime (`garnish-runtime`: kitchen's), so each
//! leaves a run record in `.garnish/`, and an identical run reuses its result. The same op ids an
//! agent or a script uses (`garnish:anova`).

//!
//! | File | What |
//! |---|---|
//! | [`open`] | opening a table, and the active table as a file |
//! | [`statistics`] | the quick statistics, as one pipeline |
//! | [`pipeline`] | a pipeline of the Pipeline workspace |
//! | [`results`] | a run's result tables, kept by the runtime |

mod open;
mod pipeline;
mod results;
mod statistics;

#[cfg(test)]
mod tests;

pub use open::OpenJob;
#[cfg(not(target_family = "wasm"))]
pub use open::{ShownRows, keep_code_answer};
pub(crate) use open::{TableRef, table_format};
pub use pipeline::{PipelineJob, PipelineOutcome};
pub use results::KeptResult;
pub(crate) use results::{kept_result, test_line};
pub use statistics::{RunJob, RunOutcome};
