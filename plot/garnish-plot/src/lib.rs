//! garnish plot: what makes garnish more than generic processing.
//!
//! The domain is built on the layers below (core, library, engine) and reaches the front ends only
//! through registration points, never by them naming its types:
//!
//! | Front end | Registration point | Here |
//! |---|---|---|
//! | formats (every front end) | `garnish_io::Formats::register_first` | [`register_formats`] |
//! | pipelines (every front end) | `garnish_pipeline::run::Registry::register` | [`register_ops`] |
//! | the app | `garnish_app_core::AppPlugin` | `plugins/app/garnish-app-plot` |
//! | Python | a submodule of the one extension | `bindings/python/garnish-py-plot` |
//!
//! Domain types that grew into `garnish-core` in earlier projects (recordings and time in
//! dsp-kitchen) belong here.

use garnish_io::Formats;

/// Adds the domain's file formats, before the generic ones (they are more specific).
pub fn register_formats(_formats: &mut Formats) {
    // formats.register_first(Box::new(MyFormat));
}

/// Adds the domain's pipeline operations.
#[cfg(feature = "run")]
pub fn register_ops(_registry: &mut garnish_pipeline::run::Registry) {
    // registry.register("my_op", run_my_op);
}
