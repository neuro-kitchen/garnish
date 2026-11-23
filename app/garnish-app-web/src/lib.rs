//! The garnish app in a browser tab: the entry point only. Everything the app does is
//! `garnish-app-core`, the same as the desktop's.
//!
//! Built by `build.sh` (nightly: gpui's web platform needs it) into `dist/`: `index.html` (a
//! loader that checks the browser before anything large is downloaded), `mt/` (the app, threaded)
//! and `engine/` (`garnish-engine-web`, which computes on the browser's GPU in a worker of its own).
#![cfg(target_family = "wasm")]

use std::sync::Arc;

use gpui_kit::component::TitleBar;
use gpui_kit::{App, AppContext as _, TitlebarOptions, WindowOptions};
use garnish_app_core::plugin::{self, AppPlugin};
use garnish_app_core::workbench::Workbench;
use garnish_session::Document;
use wasm_bindgen::prelude::*;

/// The font the page brings (a browser gives it none).
const FONT: &str = "Adwaita Sans";

unsafe extern "C" {
    /// Runs the static constructors (the `inventory` registrations of GPUI's actions and CubeCL's
    /// IR). Naming it here matters beyond calling it: when no code calls it, the linker wraps
    /// **every** export in a function that runs all constructors first, so each value that
    /// crosses to JavaScript (thousands per frame) paid for them (dsp-kitchen, 2026-11-15: about
    /// half the frame's time in WebAssembly).
    fn __wasm_call_ctors();
}

/// What the page draws with, as the loader in `index.html` chose it after checking the browser
/// (`window.garnishWeb.drawing`: "webgpu" or "webgl"); WebGPU with a WebGL2 fallback when the page
/// was opened without the loader.
fn backend() -> gpui_kit::web::WebBackendPreference {
    use gpui_kit::web::WebBackendPreference as B;
    let chosen = web_sys::window()
        .and_then(|w| js_sys::Reflect::get(&w, &"garnishWeb".into()).ok())
        .and_then(|web| js_sys::Reflect::get(&web, &"drawing".into()).ok())
        .and_then(|d| d.as_string());
    match chosen.as_deref() {
        Some("webgpu") => B::WebGpu,
        Some("webgl") => B::WebGl,
        _ => B::Auto,
    }
}

#[wasm_bindgen(start)]
pub fn start() {
    // A panic in a page aborts with "unreachable": say what it was first (the console; the loader
    // shows `window.garnishLastPanic`)
    std::panic::set_hook(Box::new(|info| {
        let text = format!("garnish panicked: {info}");
        log::error!("{text}");
        if let Some(w) = web_sys::window() {
            let _ = js_sys::Reflect::set(&w, &"garnishLastPanic".into(), &text.into());
        }
    }));
    static CONSTRUCTED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    if !CONSTRUCTED.swap(true, std::sync::atomic::Ordering::SeqCst) {
        // SAFETY: the linker's own function; called once, before anything reads a registry
        unsafe { __wasm_call_ctors() };
    }
    garnish_core::init();
    gpui_kit::platform::web_init();
    // The plugins of the desktop app, registered before anything opens a file
    plugin::register(vec![Arc::new(garnish_app_plot::Plugin) as Arc<dyn AppPlugin>]);
    let threads = true;
    let platform = std::rc::Rc::new(gpui_kit::web::WebPlatform::new_with_backend(threads, backend()));
    let application = gpui_kit::Application::with_platform(platform);
    application.run(|cx: &mut App| {
        cx.text_system()
            .add_fonts(vec![std::borrow::Cow::Borrowed(include_bytes!("AdwaitaSans-Regular.ttf").as_slice())])
            .expect("the font");
        gpui_kit::init(cx);
        gpui_kit::component::Theme::global_mut(cx).font_family = FONT.into();
        let options = WindowOptions {
            titlebar: Some(TitlebarOptions { title: Some("garnish".into()), ..TitleBar::title_bar_options() }),
            ..Default::default()
        };
        gpui_kit::open_window(options, cx, |window, cx| {
            cx.new(|cx| Workbench::new(Document::new("untitled"), window, cx))
        })
        .expect("the browser window");
        log::info!("garnish-app: window open");
    });
}
