//! Which pairs differ, after an omnibus test.

use garnish_core::Table;
use garnish_ops::pairwise::{PairTest, Pairwise, pairwise_table};
use garnish_ops::posthoc::{dunn_table, tukey_hsd_table};

use super::common::{Params, err, parse_corr};
use crate::OpOutput;
use crate::params::{bool_param, parse_list, str_param};

/// The ops of this file.
pub(super) const OPS: &[&str] = &["garnish:pairwise", "garnish:tukey_hsd", "garnish:dunn"];

pub(super) fn run(op_id: &str, p: &Params, t: &Table) -> Result<OpOutput, String> {
    let value = || str_param(p, "value", "value");
    let groups_by = |default: &'static str| parse_list(str_param(p, "by", default));
    match op_id {
        "garnish:pairwise" => {
            let test = if bool_param(p, "rank", false) { PairTest::MannWhitney } else { PairTest::Welch };
            let correction = parse_corr(str_param(p, "correction", "holm"));
            Ok(OpOutput::Table(
                pairwise_table(t, value(), &groups_by("group"), Pairwise { test, correction }).map_err(err)?,
            ))
        }
        "garnish:tukey_hsd" => Ok(OpOutput::Table(tukey_hsd_table(t, value(), &groups_by("group")).map_err(err)?)),
        "garnish:dunn" => Ok(OpOutput::Table(
            dunn_table(t, value(), &groups_by("group"), parse_corr(str_param(p, "correction", "holm"))).map_err(err)?,
        )),
        other => Err(format!("unknown garnish op `{other}`")),
    }
}
