//! Safe compute runtime detection and selection (following `lucem-viewmodels/src/data/device.rs`).
//!
//! Always checks `ComputeTarget::is_usable()` before selecting a GPU backend so machines without
//! a CUDA or ROCm driver never panic on a device thread, and surfaces plain-language reasons when
//! a requested backend cannot run.

use garnish_core::compute::ComputeTarget;

/// One compiled-in compute backend option shown in Settings → Compute.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuntimeOption {
    /// Short identifier (`"cuda"`, `"wgpu"`, `"hip"`, `"cpu"`).
    pub id: String,
    /// Plain-language label (`"GPU · CUDA"`, `"GPU · Vulkan / Metal"`, `"GPU · ROCm"`, `"CPU"`).
    pub title: String,
    /// Whether this machine's driver/hardware can open it.
    pub usable: bool,
    /// Why it cannot run here, when `!usable`.
    pub reason: Option<String>,
}

/// Resolved compute runtime state for the active window.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ComputeState {
    /// User preference (`None` = Automatic).
    pub preferred: Option<String>,
    /// Active target selected after `is_usable()` checks.
    pub active: ComputeTarget,
    /// Plain-language status label (includes fallback note if preference could not run).
    pub label: String,
    /// Every compiled-in backend and whether it is usable on this machine.
    pub options: Vec<RuntimeOption>,
    /// Warning shown in Settings → Compute when the preferred backend is unusable.
    pub warning: Option<String>,
}

/// Plain-language name for a [`ComputeTarget`].
pub fn target_title(target: ComputeTarget) -> &'static str {
    match target {
        ComputeTarget::Cuda => "GPU · CUDA",
        ComputeTarget::Wgpu => "GPU · Vulkan / Metal",
        ComputeTarget::Hip => "GPU · ROCm",
        ComputeTarget::Cpu => "CPU",
    }
}

/// Probes compiled-in compute targets safely (never opens an unusable GPU driver).
///
/// Resolution order:
/// 1. `preferred` (from Settings) if parseable and `is_usable()`
/// 2. `GARNISH_BACKEND` env var if set and `is_usable()`
/// 3. First `is_usable()` target in `ComputeTarget::available()`
/// 4. `ComputeTarget::Cpu` fallback
pub fn probe_compute(preferred: Option<&str>) -> ComputeState {
    let available = ComputeTarget::available();
    let options: Vec<RuntimeOption> = available
        .iter()
        .map(|&t| RuntimeOption {
            id: t.name().to_string(),
            title: target_title(t).to_string(),
            usable: t.is_usable(),
            reason: t.unusable_reason().map(String::from),
        })
        .collect();

    let pref_clean = preferred.filter(|s| !s.is_empty());
    let pref_parsed = pref_clean.and_then(|s| ComputeTarget::parse(s).ok());
    let chosen_pref = pref_parsed.filter(|t| t.is_usable());

    let env_usable = ComputeTarget::from_env().ok().filter(|t| t.is_usable());
    let first_usable = available.iter().copied().find(|t| t.is_usable());

    let active = chosen_pref
        .or(env_usable)
        .or(first_usable)
        .unwrap_or(ComputeTarget::Cpu);

    let warning = pref_parsed.filter(|&t| t != active).map(|t| {
        let why = t.unusable_reason().unwrap_or("not usable on this machine");
        format!("{} cannot run here: {why}. Using {} instead.", t.name().to_uppercase(), target_title(active))
    });

    let label = match pref_parsed.filter(|&t| t != active) {
        Some(t) => format!(
            "{} ({} chosen: {})",
            target_title(active),
            t.name().to_uppercase(),
            t.unusable_reason().unwrap_or("not usable")
        ),
        None => target_title(active).to_string(),
    };

    ComputeState {
        preferred: pref_clean.map(String::from),
        active,
        label,
        options,
        warning,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn probe_never_panics_and_falls_back_safely() {
        let auto = probe_compute(None);
        assert!(!auto.label.is_empty());
        assert!(!auto.options.is_empty());

        let cpu = probe_compute(Some("cpu"));
        assert_eq!(cpu.active, ComputeTarget::Cpu);
    }
}
