//! Curating a table in Explore: kitchen's table steps ([`CurationOpKind`]), each on or off, run in
//! order without changing the source, with what each did to the rows and columns.

use serde::{Deserialize, Serialize};

pub use kitchen_dataframe::{ArithOp, FilterCmp, Step as CurationOpKind};

use crate::Table;

/// A toggleable step in the Explore curation pipeline.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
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
            CurationOpKind::GroupBy { .. } => "group_by",
            CurationOpKind::Sql { .. } => "sql",
        }
    }

    pub fn summary(&self) -> String {
        match &self.kind {
            CurationOpKind::DropNulls { column } => column.as_deref().unwrap_or("all columns").to_string(),
            CurationOpKind::FillNullMedian { column } => {
                format!("{} → median", column.as_deref().unwrap_or("numeric cols"))
            }
            CurationOpKind::Filter { column, cmp, value } => format!("{column} {} {value}", cmp.symbol()),
            CurationOpKind::Sort { column, descending } => format!("{column} {}", if *descending { "↓" } else { "↑" }),
            CurationOpKind::Mutate { name, left, arith, right } => {
                format!("{name} = {left} {} {right}", arith.symbol())
            }
            CurationOpKind::ZScore { column, alias } => format!("{alias} = z({column})"),
            CurationOpKind::GroupBy { keys, .. } => format!("by {}", keys.join(", ")),
            // The query on one line (it can span several)
            CurationOpKind::Sql { query } => query.split_whitespace().collect::<Vec<_>>().join(" "),
        }
    }
}

/// What one step did, from [`apply_curation`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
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

/// A curated table, and what each step did.
#[derive(Debug, Clone)]
pub struct CurationOutput {
    pub table: Table,
    pub reports: Vec<CurationStepReport>,
    pub derived_columns: Vec<String>,
}

impl CurationOutput {
    /// The table, or the first step that failed.
    pub fn into_table(self, steps: &[CurationStep]) -> Result<Table, String> {
        match self.reports.iter().find(|r| r.error.is_some()) {
            Some(r) => {
                let name = steps.iter().find(|s| s.id == r.id).map_or("step", CurationStep::op_name);
                Err(format!("{name}: {}", r.error.as_deref().unwrap_or_default()))
            }
            None => Ok(self.table),
        }
    }
}

/// `source` after the enabled `steps`, in order, by kitchen-table's engine. A step that fails is
/// reported and skipped.
pub fn apply_curation(source: &Table, steps: &[CurationStep]) -> CurationOutput {
    let mut table = source.clone();
    let mut reports = Vec::with_capacity(steps.len());
    let mut derived_columns: Vec<String> = Vec::new();
    for step in steps {
        let mut report = CurationStepReport {
            id: step.id,
            rows_before: table.height(),
            rows_after: table.height(),
            cols_before: table.width(),
            cols_after: table.width(),
            skipped: !step.enabled,
            error: None,
        };
        if step.enabled {
            match table.apply(&step.kind) {
                Ok(next) => {
                    table = next;
                    report.rows_after = table.height();
                    report.cols_after = table.width();
                    if let Some(name) = step.kind.derived().filter(|n| !derived_columns.contains(n)) {
                        derived_columns.push(name);
                    }
                }
                Err(e) => report.error = Some(e.to_string()),
            }
        }
        reports.push(report);
    }
    CurationOutput { table, reports, derived_columns }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ColumnData;

    #[test]
    fn a_failing_step_is_reported_and_the_rest_run() {
        let t = Table::from_columns(vec![("x", ColumnData::F64(vec![1.0, f64::NAN, 3.0]))]).unwrap();
        let step = |id, kind| CurationStep { id, enabled: true, kind };
        let steps = [
            step(1, CurationOpKind::Sort { column: "nope".into(), descending: false }),
            step(2, CurationOpKind::DropNulls { column: None }),
            step(3, CurationOpKind::ZScore { column: "x".into(), alias: String::new() }),
        ];
        let out = apply_curation(&t, &steps);
        assert!(out.reports[0].error.is_some());
        assert_eq!(out.reports[1].delta_badge(), "3 → 2 rows");
        assert_eq!(out.derived_columns, ["x_z"]);
        assert!(out.clone().into_table(&steps).unwrap_err().starts_with("sort: "));
        assert_eq!(apply_curation(&t, &steps[1..]).into_table(&steps).unwrap().height(), 2);
    }
}
