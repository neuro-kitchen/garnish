//! Survival: Kaplan–Meier curves and the log-rank test.

use garnish_core::{ColumnData, Table};
use garnish_ops::survival::{kaplan_meier, log_rank};

use super::common::{Params, err, rows, table};
use crate::OpOutput;
use crate::params::{f64_param, parse_list, str_param};

/// The ops of this file.
pub(super) const OPS: &[&str] = &["garnish:kaplan_meier", "garnish:log_rank"];

pub(super) fn run(op_id: &str, p: &Params, t: &Table) -> Result<OpOutput, String> {
    match op_id {
        "garnish:kaplan_meier" => {
            let data = survival_rows(t, p)?;
            let mut labels: Vec<String> = Vec::new();
            for (_, _, l) in &data {
                if !labels.contains(l) {
                    labels.push(l.clone());
                }
            }
            let conf = f64_param(p, "confidence", 0.95);
            let (mut group, mut time, mut at_risk, mut ev, mut cens, mut surv, mut lo, mut hi) =
                (vec![], vec![], vec![], vec![], vec![], vec![], vec![], vec![]);
            for l in &labels {
                let (ts, es): (Vec<f64>, Vec<bool>) = data.iter().filter(|r| &r.2 == l).map(|r| (r.0, r.1)).unzip();
                let km = kaplan_meier(&ts, &es, conf).map_err(err)?;
                for pt in km.points {
                    group.push(l.clone());
                    time.push(pt.time);
                    at_risk.push(pt.at_risk as f64);
                    ev.push(pt.events as f64);
                    cens.push(pt.censored as f64);
                    surv.push(pt.survival);
                    lo.push(pt.ci_low);
                    hi.push(pt.ci_high);
                }
            }
            table(vec![
                ("group", ColumnData::Text(group)),
                ("time", ColumnData::F64(time)),
                ("at_risk", ColumnData::F64(at_risk)),
                ("events", ColumnData::F64(ev)),
                ("censored", ColumnData::F64(cens)),
                ("survival", ColumnData::F64(surv)),
                ("ci_low", ColumnData::F64(lo)),
                ("ci_high", ColumnData::F64(hi)),
            ])
        }
        "garnish:log_rank" => {
            let data = survival_rows(t, p)?;
            let mut labels: Vec<String> = Vec::new();
            for (_, _, l) in &data {
                if !labels.contains(l) {
                    labels.push(l.clone());
                }
            }
            if labels.len() != 2 {
                return Err(format!("the log-rank test needs exactly 2 groups, the table has {}", labels.len()));
            }
            let split =
                |l: &str| -> (Vec<f64>, Vec<bool>) { data.iter().filter(|r| r.2 == l).map(|r| (r.0, r.1)).unzip() };
            let ((ta, ea), (tb, eb)) = (split(&labels[0]), split(&labels[1]));
            rows(&[(format!("{} vs {}", labels[0], labels[1]), log_rank(&ta, &ea, &tb, &eb).map_err(err)?)])
        }
        other => Err(format!("unknown garnish op `{other}`")),
    }
}

/// Events as true/false: a number other than 0, or text like `1`, `true`, `yes`, `dead`, `event`.
fn events(t: &Table, col: &str) -> Result<Vec<Option<bool>>, String> {
    if t.is_numeric(col) {
        return Ok(t.values(col).map_err(err)?.into_iter().map(|v| v.map(|x| x != 0.0)).collect());
    }
    Ok(t.labels(col)
        .map_err(err)?
        .into_iter()
        .map(|s| match s.trim().to_ascii_lowercase().as_str() {
            "" => None,
            "1" | "true" | "yes" | "y" | "event" | "dead" | "died" => Some(true),
            _ => Some(false),
        })
        .collect())
}

/// Survival rows (time, event, group label).
fn survival_rows(t: &Table, p: &Params) -> Result<Vec<(f64, bool, String)>, String> {
    let times = t.values(str_param(p, "time", "time")).map_err(err)?;
    let ev = events(t, str_param(p, "event", "event"))?;
    let by = parse_list(str_param(p, "by", ""));
    let keys: Vec<Vec<String>> = by.iter().map(|c| t.labels(c).map_err(err)).collect::<Result<_, _>>()?;
    Ok((0..times.len())
        .filter_map(|r| {
            let label = keys.iter().map(|k| k[r].clone()).collect::<Vec<_>>().join(" / ");
            Some((times[r]?, ev[r]?, label))
        })
        .collect())
}

