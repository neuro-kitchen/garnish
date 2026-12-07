//! Whether an op fits in memory: estimated before it runs, refused with a plain reason when it does
//! not, unless the person says to run it anyway.

use std::sync::atomic::{AtomicBool, Ordering};

use garnish_core::Table;
use kitchen_contract::ParamValue;

use crate::Kind;
use crate::exec::Params;
use crate::kind;
use crate::params::{parse_list, str_param};

static ANYWAY: AtomicBool = AtomicBool::new(false);

/// Less than this is never checked.
const SMALL: u64 = 64_000_000;

/// Runs ops that may not fit too (until set back).
pub fn run_anyway(yes: bool) {
    ANYWAY.store(yes, Ordering::Relaxed);
}

/// Whether ops that may not fit run: [`run_anyway`], or `$GARNISH_RUN_ANYWAY` is 1.
pub fn runs_anyway() -> bool {
    ANYWAY.load(Ordering::Relaxed) || std::env::var("GARNISH_RUN_ANYWAY").is_ok_and(|v| v == "1")
}

/// About how many bytes `op_id` with `p` takes over `t`, beyond the table. No column is read.
pub fn estimate(op_id: &str, p: &Params, t: &Table) -> u64 {
    let rows = t.height() as u64;
    let op = kind(op_id);
    if op == Some(Kind::Curate) {
        // In batches, or a copy
        return if t.in_batches() { 0 } else { rows * 16 * t.width() as u64 };
    }
    let named: Vec<String> = p
        .values()
        .filter_map(|v| match v {
            ParamValue::Text(s) => Some(parse_list(s).into_iter().map(String::from).collect::<Vec<_>>()),
            _ => None,
        })
        .flatten()
        .filter(|c| t.has(c))
        .collect();
    let numeric = named.iter().filter(|c| t.is_numeric(c)).count() as u64;
    match op {
        Some(Kind::Cluster | Kind::Reduce) => {
            let all = || t.names().iter().filter(|c| t.is_numeric(c)).count() as u64;
            let n = if str_param(p, "columns", "").trim().is_empty() { all() } else { numeric };
            // The columns, the matrix both ways, and what the fit keeps for a row
            rows * (n * 24 + 64)
        }
        _ => {
            let text = named.len() as u64 - numeric;
            // A drawn point is text of its own
            let drawn = if op == Some(Kind::Figure) { 150 } else { 0 };
            rows * (numeric * 48 + text * 128 + 64 + drawn)
        }
    }
}

/// The memory free now, in bytes; none when the system does not say (a browser never does).
#[cfg(target_family = "wasm")]
fn free() -> Option<u64> {
    None
}

/// The memory free now, in bytes; none when the system does not say.
#[cfg(not(target_family = "wasm"))]
fn free() -> Option<u64> {
    let mut s = sysinfo::System::new().ok()?;
    s.refresh_memory();
    Some(s.available_memory()).filter(|b| *b > 0)
}

/// Refuses an op that does not fit.
pub fn check(op_id: &str, p: &Params, t: &Table) -> Result<(), String> {
    let need = estimate(op_id, p, t);
    if need < SMALL || runs_anyway() {
        return Ok(());
    }
    free().map_or(Ok(()), |free| fits(op_id, need, free))
}

fn fits(op_id: &str, need: u64, free: u64) -> Result<(), String> {
    // The rest is for the system and the app
    if need <= free / 10 * 8 {
        return Ok(());
    }
    let gb = |b: u64| b as f64 / 1e9;
    Err(format!(
        "{op_id} needs about {:.1} GB of memory and {:.1} GB is free: the computer may stall or close the app. Use fewer rows or columns, or run it anyway (app: Table > Run even if memory may run out; command line: --anyway; Python: GARNISH_RUN_ANYWAY=1)",
        gb(need),
        gb(free)
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use garnish_core::ColumnData;

    #[test]
    fn every_kind_of_op_is_estimated() {
        let table = |n: usize| {
            Table::from_columns(vec![
                ("value", ColumnData::F64(vec![1.0; n])),
                ("other", ColumnData::F64(vec![1.0; n])),
                ("group", ColumnData::Text(vec!["a".into(); n])),
            ])
            .unwrap()
        };
        let (small, large) = (table(100), table(1000));
        for d in crate::defs() {
            let mut p = Params::new();
            for (k, v) in [("value", "value"), ("by", "group")] {
                p.insert(k.into(), ParamValue::Text(v.into()));
            }
            let id = d.spec.id.as_str();
            let (a, b) = (estimate(id, &p, &small), estimate(id, &p, &large));
            assert!(a > 0 && b == 10 * a, "{id}: {a} {b}");
        }
        // Every column is used when none is named
        let one = Params::from([("columns".to_string(), ParamValue::Text("value".into()))]);
        assert!(estimate("garnish:pca", &one, &large) < estimate("garnish:pca", &Params::new(), &large));
        assert!(fits("x", 70, 100).is_ok());
        assert!(fits("garnish:pca", 9_000_000_000, 10_000_000_000).unwrap_err().contains("9.0 GB"));
        // A small table is never refused
        assert!(check("garnish:describe", &one, &large).is_ok());
    }
}
