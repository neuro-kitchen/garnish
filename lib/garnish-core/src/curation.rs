//! Non-destructive Polars table curation operations (`drop_nulls`, `fill_null`, `filter`, `sort`,
//! `with_columns`, `zscore`).
//!
//! Every operation takes a [`Table`] and returns a new [`Table`] without mutating the source file
//! on disk, plus a [`CurationStepReport`] with row/column deltas for the Explore UI.

use polars::prelude::*;
use serde::{Deserialize, Serialize};

use crate::{CoreError, CoreResult, Table};

/// Comparison operator for [`CurationOp::Filter`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum FilterCmp {
    Eq,
    Ne,
    Gt,
    Ge,
    Lt,
    Le,
}

impl FilterCmp {
    pub const ALL: [Self; 6] = [Self::Ne, Self::Eq, Self::Gt, Self::Ge, Self::Lt, Self::Le];

    pub fn symbol(self) -> &'static str {
        match self {
            Self::Eq => "==",
            Self::Ne => "!=",
            Self::Gt => ">",
            Self::Ge => ">=",
            Self::Lt => "<",
            Self::Le => "<=",
        }
    }
}

/// Arithmetic operator for [`CurationOp::Mutate`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ArithOp {
    Add,
    Sub,
    Mul,
    Div,
}

impl ArithOp {
    pub const ALL: [Self; 4] = [Self::Div, Self::Mul, Self::Add, Self::Sub];

    pub fn symbol(self) -> &'static str {
        match self {
            Self::Add => "+",
            Self::Sub => "-",
            Self::Mul => "*",
            Self::Div => "/",
        }
    }
}

/// One non-destructive Polars curation step in the Explore pipeline.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum CurationOpKind {
    DropNulls {
        /// `None` checks every column; `Some(col)` checks only that column.
        column: Option<String>,
    },
    FillNullMedian {
        column: Option<String>,
    },
    Filter {
        column: String,
        cmp: FilterCmp,
        value: String,
    },
    Sort {
        column: String,
        descending: bool,
    },
    Mutate {
        name: String,
        left: String,
        arith: ArithOp,
        right: String,
    },
    ZScore {
        column: String,
        alias: String,
    },
}

/// A toggleable step in the Explore curation pipeline.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CurationStep {
    pub id: u64,
    pub enabled: bool,
    pub kind: CurationOpKind,
}

impl CurationStep {
    pub fn op_name(&self) -> &'static str {
        match &self.kind {
            CurationOpKind::DropNulls { .. } => "drop_nulls",
            CurationOpKind::FillNullMedian { .. } => "fill_null",
            CurationOpKind::Filter { .. } => "filter",
            CurationOpKind::Sort { .. } => "sort",
            CurationOpKind::Mutate { .. } => "with_columns",
            CurationOpKind::ZScore { .. } => "zscore",
        }
    }

    pub fn summary(&self) -> String {
        match &self.kind {
            CurationOpKind::DropNulls { column } => {
                column.as_deref().unwrap_or("all columns").to_string()
            }
            CurationOpKind::FillNullMedian { column } => {
                format!("{} → median", column.as_deref().unwrap_or("numeric cols"))
            }
            CurationOpKind::Filter { column, cmp, value } => {
                format!("{column} {} {value}", cmp.symbol())
            }
            CurationOpKind::Sort { column, descending } => {
                format!("{column} {}", if *descending { "↓" } else { "↑" })
            }
            CurationOpKind::Mutate { name, left, arith, right } => {
                format!("{name} = {left} {} {right}", arith.symbol())
            }
            CurationOpKind::ZScore { column, alias } => format!("{alias} = z({column})"),
        }
    }
}

/// Per-step execution summary returned by [`apply_curation`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CurationStepReport {
    pub id: u64,
    pub rows_before: usize,
    pub rows_after: usize,
    pub cols_before: usize,
    pub cols_after: usize,
    pub skipped: bool,
    pub error: Option<String>,
}

impl CurationStepReport {
    pub fn delta_badge(&self) -> String {
        if self.skipped {
            return "skipped".into();
        }
        if self.error.is_some() {
            return "error".into();
        }
        if self.rows_after != self.rows_before {
            format!("{} → {} rows", self.rows_before, self.rows_after)
        } else if self.cols_after > self.cols_before {
            format!("+{} col", self.cols_after - self.cols_before)
        } else {
            "ok".into()
        }
    }
}

/// Output of applying a sequence of non-destructive [`CurationStep`]s to a [`Table`].
#[derive(Debug, Clone)]
pub struct CurationOutput {
    pub table: Table,
    pub reports: Vec<CurationStepReport>,
    pub derived_columns: Vec<String>,
}

fn polars_err(e: PolarsError) -> CoreError {
    CoreError::Table(e.to_string())
}

/// Applies `steps` non-destructively to `source`, returning the curated [`Table`] and per-step
/// row/column deltas. Steps with errors are recorded in their [`CurationStepReport`] without
/// crashing the rest of the UI.
pub fn apply_curation(source: &Table, steps: &[CurationStep]) -> CurationOutput {
    let mut df = source.frame().clone();
    let mut reports = Vec::with_capacity(steps.len());
    let mut derived_columns = Vec::new();

    for step in steps {
        let rows_before = df.height();
        let cols_before = df.width();
        if !step.enabled {
            reports.push(CurationStepReport {
                id: step.id,
                rows_before,
                rows_after: rows_before,
                cols_before,
                cols_after: cols_before,
                skipped: true,
                error: None,
            });
            continue;
        }

        let res = apply_one(&df, &step.kind, &mut derived_columns);
        match res {
            Ok(next) => {
                let rows_after = next.height();
                let cols_after = next.width();
                df = next;
                reports.push(CurationStepReport {
                    id: step.id,
                    rows_before,
                    rows_after,
                    cols_before,
                    cols_after,
                    skipped: false,
                    error: None,
                });
            }
            Err(e) => {
                reports.push(CurationStepReport {
                    id: step.id,
                    rows_before,
                    rows_after: rows_before,
                    cols_before,
                    cols_after: cols_before,
                    skipped: false,
                    error: Some(e.to_string()),
                });
            }
        }
    }

    let mut out = Table::new(df);
    for col in source.names() {
        let meta = source.meta(&col);
        let _ = out.set_meta(&col, meta);
    }
    CurationOutput { table: out, reports, derived_columns }
}

fn apply_one(df: &DataFrame, kind: &CurationOpKind, derived: &mut Vec<String>) -> CoreResult<DataFrame> {
    match kind {
        CurationOpKind::DropNulls { column } => {
            let check_cols: Vec<String> = match column {
                Some(c) => vec![c.clone()],
                None => df.get_column_names().iter().map(|s| s.to_string()).collect(),
            };
            let n = df.height();
            let mut keep = vec![true; n];
            for col_name in &check_cols {
                let col = df.column(col_name).map_err(polars_err)?;
                let series = col.as_materialized_series();
                for (i, slot) in keep.iter_mut().enumerate() {
                    if !*slot {
                        continue;
                    }
                    match series.get(i) {
                        Ok(AnyValue::Null) => *slot = false,
                        Ok(AnyValue::Float64(v)) if v.is_nan() => *slot = false,
                        Ok(AnyValue::Float32(v)) if v.is_nan() => *slot = false,
                        _ => {}
                    }
                }
            }
            let mask = BooleanChunked::new(PlSmallStr::from_static("keep"), keep);
            df.filter(&mask).map_err(polars_err)
        }
        CurationOpKind::FillNullMedian { column } => {
            let mut next = df.clone();
            let target_cols: Vec<String> = match column {
                Some(c) => vec![c.clone()],
                None => df
                    .columns()
                    .iter()
                    .filter(|c| c.dtype().is_primitive_numeric())
                    .map(|c| c.name().to_string())
                    .collect(),
            };
            for col_name in target_cols {
                let col = next.column(&col_name).map_err(polars_err)?;
                if !col.dtype().is_primitive_numeric() {
                    continue;
                }
                let f64_col = col.cast(&DataType::Float64).map_err(polars_err)?;
                let ca = f64_col.f64().map_err(polars_err)?;
                let mut valid: Vec<f64> = ca.iter().flatten().filter(|v| v.is_finite()).collect();
                if valid.is_empty() {
                    continue;
                }
                valid.sort_by(|a, b| a.total_cmp(b));
                let med = valid[valid.len() / 2];
                let filled: Vec<f64> = ca
                    .iter()
                    .map(|opt| match opt {
                        Some(v) if v.is_finite() => v,
                        _ => med,
                    })
                    .collect();
                next.with_column(Column::new(col_name.into(), filled)).map_err(polars_err)?;
            }
            Ok(next)
        }
        CurationOpKind::Filter { column, cmp, value } => {
            let col = df.column(column).map_err(polars_err)?;
            let series = col.as_materialized_series();
            let n = df.height();
            let num_rhs = value.trim().parse::<f64>().ok();
            let is_num_col = col.dtype().is_primitive_numeric();
            let mut keep = Vec::with_capacity(n);

            for i in 0..n {
                let av = series.get(i).unwrap_or(AnyValue::Null);
                let ok = if is_num_col {
                    if let (Some(rhs), Some(lhs)) = (num_rhs, any_to_f64(&av)) {
                        if !lhs.is_finite() {
                            false
                        } else {
                            match cmp {
                                FilterCmp::Eq => (lhs - rhs).abs() <= 1e-12,
                                FilterCmp::Ne => (lhs - rhs).abs() > 1e-12,
                                FilterCmp::Gt => lhs > rhs,
                                FilterCmp::Ge => lhs >= rhs,
                                FilterCmp::Lt => lhs < rhs,
                                FilterCmp::Le => lhs <= rhs,
                            }
                        }
                    } else {
                        false
                    }
                } else if matches!(av, AnyValue::Null) {
                    false
                } else {
                    let lhs = any_to_string(&av);
                    let rhs = value.trim();
                    match cmp {
                        FilterCmp::Eq => lhs == rhs,
                        FilterCmp::Ne => lhs != rhs,
                        FilterCmp::Gt => lhs.as_str() > rhs,
                        FilterCmp::Ge => lhs.as_str() >= rhs,
                        FilterCmp::Lt => lhs.as_str() < rhs,
                        FilterCmp::Le => lhs.as_str() <= rhs,
                    }
                };
                keep.push(ok);
            }
            let mask = BooleanChunked::new(PlSmallStr::from_static("filter"), keep);
            df.filter(&mask).map_err(polars_err)
        }
        CurationOpKind::Sort { column, descending } => {
            let opts = SortMultipleOptions::default().with_order_descending(*descending);
            df.sort([column.as_str()], opts).map_err(polars_err)
        }
        CurationOpKind::Mutate { name, left, arith, right } => {
            let out_name = if name.trim().is_empty() { "derived" } else { name.trim() };
            let lc = df.column(left).map_err(polars_err)?.cast(&DataType::Float64).map_err(polars_err)?;
            let rc = df.column(right).map_err(polars_err)?.cast(&DataType::Float64).map_err(polars_err)?;
            let la = lc.f64().map_err(polars_err)?;
            let ra = rc.f64().map_err(polars_err)?;
            let vals: Vec<Option<f64>> = la
                .iter()
                .zip(ra.iter())
                .map(|(a, b)| match (a, b) {
                    (Some(x), Some(y)) if x.is_finite() && y.is_finite() => match arith {
                        ArithOp::Add => Some(x + y),
                        ArithOp::Sub => Some(x - y),
                        ArithOp::Mul => Some(x * y),
                        ArithOp::Div => if y.abs() > 1e-12 { Some(x / y) } else { None },
                    },
                    _ => None,
                })
                .collect();
            let mut next = df.clone();
            next.with_column(Column::new(out_name.into(), vals)).map_err(polars_err)?;
            if !derived.iter().any(|d| d == out_name) {
                derived.push(out_name.to_string());
            }
            Ok(next)
        }
        CurationOpKind::ZScore { column, alias } => {
            let out_name = if alias.trim().is_empty() {
                format!("{column}_z")
            } else {
                alias.trim().to_string()
            };
            let c = df.column(column).map_err(polars_err)?.cast(&DataType::Float64).map_err(polars_err)?;
            let ca = c.f64().map_err(polars_err)?;
            let valid: Vec<f64> = ca.iter().flatten().filter(|v| v.is_finite()).collect();
            let n = valid.len().max(1) as f64;
            let mean = valid.iter().sum::<f64>() / n;
            let var = valid.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / n;
            let sd = var.sqrt().max(1e-12);
            let vals: Vec<Option<f64>> = ca
                .iter()
                .map(|opt| opt.filter(|v| v.is_finite()).map(|v| (v - mean) / sd))
                .collect();
            let mut next = df.clone();
            next.with_column(Column::new(out_name.as_str().into(), vals)).map_err(polars_err)?;
            if !derived.iter().any(|d| d == &out_name) {
                derived.push(out_name);
            }
            Ok(next)
        }
    }
}

fn any_to_f64(av: &AnyValue<'_>) -> Option<f64> {
    match av {
        AnyValue::Float64(v) => Some(*v),
        AnyValue::Float32(v) => Some(*v as f64),
        AnyValue::Int64(v) => Some(*v as f64),
        AnyValue::Int32(v) => Some(*v as f64),
        AnyValue::Int16(v) => Some(*v as f64),
        AnyValue::Int8(v) => Some(*v as f64),
        AnyValue::UInt64(v) => Some(*v as f64),
        AnyValue::UInt32(v) => Some(*v as f64),
        AnyValue::UInt16(v) => Some(*v as f64),
        AnyValue::UInt8(v) => Some(*v as f64),
        _ => None,
    }
}

fn any_to_string(av: &AnyValue<'_>) -> String {
    match av {
        AnyValue::String(s) => (*s).to_string(),
        AnyValue::StringOwned(s) => s.to_string(),
        other => other.to_string(),
    }
}
