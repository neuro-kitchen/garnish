//! garnish in a browser tab: the entry point only. The screens are `garnish-app-views` and
//! `garnish-app-viewmodels`, the same as the desktop's; what differs is the runtime that does the work:
//! the server that served the page (`garnish serve`, kitchen's runtime API over WebTransport,
//! Connect where UDP is blocked), or, for a page alone (GitHub Pages), its own engine worker
//! (garnish-engine-web) on the files the user picks. The page holds only what is on screen.
//!
//! Built by `build.sh` (nightly: GPUI's web platform needs it) into `dist/`.
#![cfg(target_family = "wasm")]

use std::path::PathBuf;
use std::sync::Arc;

use garnish_app_runtime::platform::remote;
use garnish_app_viewmodels::AppViewModel;
use gpui_kit::component::TitleBar;
use gpui_kit::{App, TaskExt as _, TitlebarOptions, WindowOptions};
use kitchen_ui::icons::AppAssets;
use kitchen_ui::theme::{self, Look, Palette};
use kitchen_web::page as web_client;
use wasm_bindgen::prelude::*;

/// The engine worker's script, next to the page (build.sh puts it in dist/engine/).
const ENGINE_SCRIPT: &str = "./engine/engine-worker.js?module=./garnish_engine_web.js";

unsafe extern "C" {
    /// The static constructors (GPUI's actions). Named so the linker does not wrap every export
    /// in a call to them (dsp-kitchen measured half a frame spent there).
    fn __wasm_call_ctors();
}

/// The value of `name` in the page's address (`?name=value`), decoded.
fn link_parameter(name: &str) -> Option<String> {
    let search = web_sys::window()?.location().search().ok()?;
    let value =
        search.trim_start_matches('?').split('&').find_map(|pair| pair.strip_prefix(name)?.strip_prefix('='))?;
    js_sys::decode_uri_component(value).ok().map(String::from).filter(|v| !v.is_empty())
}

/// What the start page chose to draw with (`window.garnishWeb.drawing`).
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

/// Signs in to the page's server (kitchen-web's shared sign-in): the link's code, else the kept
/// token, else a code the user types (asked until one works or they cancel).
async fn sign_in(info: &kitchen_network::pair::ServeInfo) -> Result<Arc<web_client::PageLink>, String> {
    let server = info.server.clone().unwrap_or_else(|| "the server".into());
    let ask: kitchen_web::sign_in::Ask = Box::new(move |why: Option<String>| {
        let prompt = match why {
            Some(why) => format!("Not paired ({why}). Pairing code from {server}:"),
            None => format!("Pairing code from {server} (`garnish serve` printed it):"),
        };
        Box::pin(async move {
            web_sys::window()
                .and_then(|w| w.prompt_with_message(&prompt).ok().flatten())
                .map(|c| c.trim().to_string())
                .filter(|c| !c.is_empty())
        })
    });
    kitchen_web::sign_in::sign_in(info, true, ask).await
}

/// The page's runtime: its server's (signed in) or its own engine; what to say about it.
async fn connect() -> Result<String, String> {
    match web_client::serve_info().await? {
        Some(info) => {
            let link = sign_in(&info).await?;
            let w = link.welcome().clone();
            let transport = link.transport();
            remote::set_link(link);
            Ok(format!(
                "Connected to {} as {} ({}, {transport:?}): its tables are under File → Open",
                w.server_name, w.peer_name, w.permission
            ))
        }
        None => {
            let (link, why) = web_client::start_worker(ENGINE_SCRIPT).await?;
            remote::set_link(link);
            let limits = if why.is_empty() { String::new() } else { format!(" ({why})") };
            Ok(format!("Runs in this browser: File → Open picks tables (read here, never uploaded){limits}"))
        }
    }
}

#[wasm_bindgen(start)]
pub fn start() {
    std::panic::set_hook(Box::new(|info| {
        let text = format!("garnish panicked: {info}");
        console_error(&text);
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
    kitchen_network::set_service(kitchen_network::Service {
        name: "garnish",
        alpn: b"garnish-rt/1",
        pair_alpn: b"garnish-pair/1",
    });
    gpui_kit::platform::web_init();
    kitchen_threads::start_browser_pool();
    let threads = garnish_app_runtime::platform::THREADS;
    let platform = std::rc::Rc::new(gpui_kit::web::WebPlatform::new_with_backend(threads, backend()));
    let application = gpui_kit::Application::with_platform(platform);
    log::info!("garnish: threads in this build: {threads}, drawing: {:?}", backend());
    application.with_assets(AppAssets::new().all_icons()).run(|cx: &mut App| {
        // A page has no system fonts: without one of its own, the first text drawn panics
        // (Adwaita Sans, SIL Open Font License, as lucem's page; gpui falls back to it by name)
        cx.text_system()
            .add_fonts(vec![std::borrow::Cow::Borrowed(include_bytes!("AdwaitaSans-Regular.ttf").as_slice())])
            .expect("the font");
        gpui_kit::init(cx);
        theme::fonts::load(cx);
        let dark = web_sys::window()
            .and_then(|w| w.match_media("(prefers-color-scheme: light)").ok().flatten())
            .is_none_or(|m| !m.matches());
        theme::use_look(Look::new(Palette::PAPRIKA).with_dark(dark), cx);
        garnish_app_views::bind_keys(cx);
        // The runtime first (the screens ask it for everything), then the window
        cx.spawn(async move |cx| {
            let said = connect().await;
            let _ = cx.update(|cx| {
                let Some(runtime) = remote::runtime() else {
                    console_error(&format!("garnish: no runtime: {}", said.err().unwrap_or_default()));
                    return;
                };
                let mut vm =
                    AppViewModel::new(runtime, PathBuf::from("."), garnish_app_runtime::platform::host_label());
                match &said {
                    Ok(s) => vm.status = s.clone(),
                    Err(e) => vm.error = Some(e.clone()),
                }
                // A link to a table: `…/index.html?open=<path under the served folder>`
                if let Some(path) = link_parameter("open") {
                    vm.open_path(PathBuf::from(path));
                }
                let options = WindowOptions {
                    titlebar: Some(TitlebarOptions { title: Some("garnish".into()), ..TitleBar::title_bar_options() }),
                    ..Default::default()
                };
                garnish_app_views::open_shell(vm, options, cx).detach_and_log_err(cx);
            });
        })
        .detach();
    });
}

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_namespace = console, js_name = error)]
    fn console_error(s: &str);
}
