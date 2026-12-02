//! What differs between the desktop and a browser tab, in one place (as dsp-kitchen's and lucem's
//! `platform`): each target's file gives the same names.
//!
//! | | desktop | browser, served | browser, alone (GitHub Pages) |
//! |---|---|---|---|
//! | threads | the system's | web workers | web workers |
//! | a lock on the UI thread | waits | may not wait: spins | spins |
//! | tables | the disk, a file dialog | the server's folder | files the user picks |
//! | the work | garnish's runtime in this process | `garnish serve` (WebTransport, Connect) | the engine worker |
//! | Console, Python ops | yes | on the server | no |
//! | the session | the project's `.garnish/` | browser storage | browser storage |

#[cfg(not(target_family = "wasm"))]
mod desktop;
#[cfg(not(target_family = "wasm"))]
pub use desktop::*;

#[cfg(target_family = "wasm")]
mod web;
#[cfg(target_family = "wasm")]
pub use web::*;

/// The page's link to its runtime, on this target (none on the desktop).
#[cfg(not(target_family = "wasm"))]
#[path = "desktop_remote.rs"]
pub mod remote;
#[cfg(target_family = "wasm")]
#[path = "web_remote.rs"]
pub mod remote;

use std::sync::{Mutex, MutexGuard};

/// Locks `mutex`. On a browser page's main thread a lock may not wait (`Atomics.wait` traps
/// there), so it is tried until free; the app's shared locks are held for a few instructions.
pub fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    if cfg!(target_family = "wasm") {
        loop {
            match mutex.try_lock() {
                Ok(guard) => return guard,
                Err(std::sync::TryLockError::Poisoned(e)) => return e.into_inner(),
                Err(std::sync::TryLockError::WouldBlock) => std::hint::spin_loop(),
            }
        }
    }
    mutex.lock().unwrap_or_else(|e| e.into_inner())
}

/// Whether tables are opened from this computer's disk (a file dialog, recent files).
pub const LOCAL_FILES: bool = cfg!(not(target_family = "wasm"));

/// Whether the Console (kitchen-scripts, Python) runs in this process.
pub const CONSOLE: bool = cfg!(not(target_family = "wasm"));

/// Whether work can wait for an answer on a thread of its own (any computer, or a browser build
/// with threads).
pub const THREADS: bool = cfg!(any(not(target_family = "wasm"), target_feature = "atomics"));
