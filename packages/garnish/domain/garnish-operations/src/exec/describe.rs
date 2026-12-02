//! Describing values and checking normality.

use garnish_core::Table;
use garnish_ops::describe::{Describe, describe_table};
use garnish_ops::normality::{ks_1samp_normal, shapiro_wilk};

use super::common::{Params, err, rows};
use crate::OpOutput;
use crate::params::{f64_param, parse_list, str_param};

/// The ops of this file.
pub(super) const OPS: &[&str] = &["garnish:describe", "garnish:shapiro_wilk", "garnish:ks_normal"];

pub(super) fn run(op_id: &str, p: &Params, t: &Table) -> Result<OpOutput, String> {
    let value = || str_param(p, "value", "value");
    let groups_by = |default: &'static str| parse_list(str_param(p, "by", default));
    match op_id {
        "garnish:describe" => {
            let out =
                describe_table(t, value(), &groups_by(""), Describe { confidence: f64_param(p, "confidence", 0.95) })
                    .map_err(err)?;
            Ok(OpOutput::Table(out))
        }
        "garnish:shapiro_wilk" => {
            let by = groups_by("");
            if by.is_empty() {
                let v: Vec<f64> = t.values(value()).map_err(err)?.into_iter().flatten().collect();
                return rows(&[(value().to_string(), shapiro_wilk(&v).map_err(err)?)]);
            }
            let groups = t.groups(value(), &by).map_err(err)?;
            let results = groups
                .iter()
                .map(|g| Ok((g.label(), shapiro_wilk(&g.values).map_err(err)?)))
                .collect::<Result<Vec<_>, String>>()?;
            rows(&results)
        }
        "garnish:ks_normal" => {
            let v: Vec<f64> = t.values(value()).map_err(err)?.into_iter().flatten().collect();
            rows(&[(value().to_string(), ks_1samp_normal(&v, None, None).map_err(err)?)])
        }
        other => Err(format!("unknown garnish op `{other}`")),
    }
}
