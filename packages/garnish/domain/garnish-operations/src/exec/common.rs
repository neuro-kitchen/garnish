//! What the ops share: errors as text, parsing choices, result tables, groups and pairs of columns.

use std::collections::BTreeMap;

use garnish_core::{ColumnData, Table};
use garnish_ops::corrections::Correction;
use garnish_ops::dist::Alternative;
use garnish_ops::result::{TestResult, results_table};
use kitchen_contract::ParamValue;

use crate::OpOutput;
use crate::params::{parse_list, str_param};

pub(crate) type Params = BTreeMap<String, ParamValue>;

pub(super) fn err(e: impl ToString) -> String {
    e.to_string()
}

pub(super) fn parse_alt(s: &str) -> Alternative {
    match s {
        "less" => Alternative::Less,
        "greater" => Alternative::Greater,
        _ => Alternative::TwoSided,
    }
}

pub(super) fn parse_corr(s: &str) -> Correction {
    match s {
        "none" => Correction::None,
        "bonferroni" => Correction::Bonferroni,
        "sidak" => Correction::Sidak,
        "fdr" => Correction::BenjaminiHochberg,
        _ => Correction::Holm,
    }
}

pub(super) fn rows(results: &[(String, TestResult)]) -> Result<OpOutput, String> {
    Ok(OpOutput::Table(results_table(results).map_err(err)?))
}

pub(super) fn table(cols: Vec<(&str, ColumnData)>) -> Result<OpOutput, String> {
    Ok(OpOutput::Table(Table::from_columns(cols).map_err(err)?))
}

/// Two groups of `value` by `by`, exactly two.
pub(super) fn two_groups(t: &Table, p: &Params, what: &str) -> Result<(String, Vec<f64>, Vec<f64>), String> {
    let by = parse_list(str_param(p, "by", "group"));
    let groups = t.groups(str_param(p, "value", "value"), &by).map_err(err)?;
    if groups.len() != 2 {
        return Err(format!("{what} needs exactly 2 groups, the table has {}", groups.len()));
    }
    Ok((format!("{} vs {}", groups[0].label(), groups[1].label()), groups[0].values.clone(), groups[1].values.clone()))
}

/// Two paired columns `x`, `y` (rows with both).
pub(super) fn paired_columns(t: &Table, p: &Params) -> Result<(String, Vec<f64>, Vec<f64>), String> {
    let (x, y) = (str_param(p, "x", "before"), str_param(p, "y", "after"));
    let (xv, yv) = (t.values(x).map_err(err)?, t.values(y).map_err(err)?);
    let (a, b): (Vec<f64>, Vec<f64>) = xv.into_iter().zip(yv).filter_map(|(a, b)| Some((a?, b?))).unzip();
    Ok((format!("{x} vs {y}"), a, b))
}

/// A table's column as data (for re-building a table with extra columns).
pub(super) fn column_of(t: &Table, name: &str) -> ColumnData {
    if t.is_numeric(name) {
        ColumnData::F64(t.values(name).unwrap_or_default().into_iter().map(|v| v.unwrap_or(f64::NAN)).collect())
    } else {
        ColumnData::Text(t.labels(name).unwrap_or_default())
    }
}
