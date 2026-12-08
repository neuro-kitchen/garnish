//! garnish app's runtime side that is not garnish's work: where the app runs (the desktop or a
//! browser tab) and, in a tab, its link to the runtime that does the work (`garnish serve`, or the
//! page's own engine worker). Below `garnish-app-viewmodels`, which call [`platform`] and have no `cfg`
//! of their own (dsp-kitchen's layout).

pub mod platform;
