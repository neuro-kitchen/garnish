//! The garnish engine in a browser worker: what `garnish serve` is to a page served by a server, this
//! is to a page that runs alone (GitHub Pages). It runs in a dedicated web worker, so the page keeps
//! drawing while it computes.
//!
//! The page sends the same requests it sends a server (`garnish-stream`) and gets the same answers,
//! so the app's web build (`garnish-app-web`) does not know which one it talks to.
#![cfg(target_family = "wasm")]

use wasm_bindgen::prelude::*;
/// Start-up (asynchronous, as a worker's start-up may need to be later).
#[wasm_bindgen]
pub async fn start() -> Result<(), JsValue> {
    garnish_core::init();
    Ok(())
}

/// The node ids of a pipeline spec (JSON) in the order they run, or why it cannot run.
#[wasm_bindgen]
pub fn pipeline_order(spec: &str) -> Result<Vec<String>, JsValue> {
    let spec: garnish_pipeline::PipelineSpec =
        serde_json::from_str(spec).map_err(|e| JsValue::from_str(&e.to_string()))?;
    let order = spec.order().map_err(|e| JsValue::from_str(&e.to_string()))?;
    Ok(order.into_iter().map(|n| n.id.clone()).collect())
}
