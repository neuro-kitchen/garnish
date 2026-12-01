//! Tables: garnish's base data.
//!
//! A [`Table`] is a Polars [`DataFrame`] with a little more than Polars knows about each column:
//! its [`Role`] (a measurement, a grouping, an identifier), its unit and a label for axes and
//! legends. Results are tables too: a test's statistic and p-value, a summary per group.
//!
//! Operations and figures read a table through [`Table::values`], [`Table::labels`] and
//! [`Table::groups`] (plain `f64` and `String` vectors), so only this file depends on Polars' API.

use std::collections::BTreeMap;

use polars::prelude::*;
use serde::{Deserialize, Serialize};

use crate::{CoreError, CoreResult};

/// What a column is for.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    /// A value measured (a firing rate, an intensity): what statistics describe and test.
    Measure,
    /// A grouping (a condition, a genotype, a treatment): what statistics compare.
    Group,
    /// An identifier (an animal, a cell, a recording): what repeated measures pair by.
    Id,
    /// Anything else.
    #[default]
    Other,
}

/// What garnish knows about a column beyond its values.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ColumnMeta {
    #[serde(default)]
    pub role: Role,
    /// Its unit (`Hz`, `µm²`), shown on axes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unit: Option<String>,
    /// What to call it on a figure, when not its name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
}

/// One column's values, to build a table from.
#[derive(Debug, Clone, PartialEq)]
pub enum ColumnData {
    F64(Vec<f64>),
    U64(Vec<u64>),
    Text(Vec<String>),
}

impl ColumnData {
    fn len(&self) -> usize {
        match self {
            Self::F64(v) => v.len(),
            Self::U64(v) => v.len(),
            Self::Text(v) => v.len(),
        }
    }
}

/// The values of one group: its key (one label per grouping column) and its measurements.
#[derive(Debug, Clone, PartialEq)]
pub struct Group {
    pub key: Vec<String>,
    pub values: Vec<f64>,
    /// Rows left out: a missing or not-a-number measurement.
    pub missing: usize,
}

impl Group {
    /// The key as one label (`"control"`, `"KO / day 3"`).
    pub fn label(&self) -> String {
        self.key.join(" / ")
    }
}

/// A data frame with its columns' roles, units and labels.
#[derive(Debug, Clone, Default)]
pub struct Table {
    frame: DataFrame,
    meta: BTreeMap<String, ColumnMeta>,
}

fn table_error(e: PolarsError) -> CoreError {
    CoreError::Table(e.to_string())
}

impl Table {
    pub fn new(frame: DataFrame) -> Self {
        Self { frame, meta: BTreeMap::new() }
    }

    /// A table from named columns of equal length (results, examples, tests).
    pub fn from_columns(columns: Vec<(&str, ColumnData)>) -> CoreResult<Self> {
        if let Some((first, rest)) = columns.split_first() {
            if let Some((name, data)) = rest.iter().find(|(_, d)| d.len() != first.1.len()) {
                return Err(CoreError::Table(format!(
                    "column {name} has {} values, {} has {}",
                    data.len(),
                    first.0,
                    first.1.len()
                )));
            }
        }
        let columns: Vec<Column> = columns
            .into_iter()
            .map(|(name, data)| match data {
                ColumnData::F64(v) => Column::new(name.into(), v),
                ColumnData::U64(v) => Column::new(name.into(), v),
                ColumnData::Text(v) => Column::new(name.into(), v),
            })
            .collect();
        let height = columns.first().map_or(0, Column::len);
        Ok(Self::new(DataFrame::new(height, columns).map_err(table_error)?))
    }

    /// This table with `other`'s columns added (same height; a column of the same name is
    /// replaced). Roles and units of both are kept. Used for derived columns: PCA scores, cluster
    /// labels, residuals.
    pub fn with_columns_of(&self, other: &Table) -> CoreResult<Table> {
        if other.height() != self.height() {
            return Err(CoreError::Table(format!("{} rows cannot join a table of {}", other.height(), self.height())));
        }
        let mut frame = self.frame.clone();
        for c in other.frame.columns() {
            frame.with_column(c.clone()).map_err(table_error)?;
        }
        let mut meta = self.meta.clone();
        meta.extend(other.meta.clone());
        Ok(Table { frame, meta })
    }

    /// The data frame, for what the accessors do not cover.
    pub fn frame(&self) -> &DataFrame {
        &self.frame
    }

    pub fn into_frame(self) -> DataFrame {
        self.frame
    }

    /// Rows.
    pub fn height(&self) -> usize {
        self.frame.height()
    }

    /// Column names, in order.
    pub fn names(&self) -> Vec<String> {
        self.frame.get_column_names().iter().map(|n| n.to_string()).collect()
    }

    pub fn has(&self, column: &str) -> bool {
        self.frame.column(column).is_ok()
    }

    pub fn meta(&self, column: &str) -> ColumnMeta {
        self.meta.get(column).cloned().unwrap_or_default()
    }

    /// Sets a column's role, unit and label; the column must exist.
    pub fn set_meta(&mut self, column: &str, meta: ColumnMeta) -> CoreResult<()> {
        self.column(column)?;
        self.meta.insert(column.to_string(), meta);
        Ok(())
    }

    /// The columns with `role`, in order.
    pub fn with_role(&self, role: Role) -> Vec<String> {
        self.names().into_iter().filter(|n| self.meta(n).role == role).collect()
    }

    /// The column's label for a figure: its label, else its name, with its unit (`rate (Hz)`).
    pub fn axis_label(&self, column: &str) -> String {
        let meta = self.meta(column);
        let name = meta.label.unwrap_or_else(|| column.to_string());
        match meta.unit {
            Some(unit) => format!("{name} ({unit})"),
            None => name,
        }
    }

    fn column(&self, column: &str) -> CoreResult<&Column> {
        self.frame
            .column(column)
            .map_err(|_| CoreError::Table(format!("no column {column:?} (the table has {})", self.names().join(", "))))
    }

    /// Whether a column holds numbers (by its type: text that would parse as numbers is text).
    pub fn is_numeric(&self, column: &str) -> bool {
        self.column(column).is_ok_and(|c| c.dtype().is_primitive_numeric())
    }

    /// A column as numbers (`None`: missing, or not a number).
    pub fn values(&self, column: &str) -> CoreResult<Vec<Option<f64>>> {
        let cast = self
            .column(column)?
            .cast(&DataType::Float64)
            .map_err(|e| CoreError::Table(format!("column {column:?} is not numeric: {e}")))?;
        let values = cast.f64().map_err(table_error)?;
        Ok(values.iter().map(|v| v.filter(|x| x.is_finite())).collect())
    }

    /// A column as labels (any type, written as text; missing values as an empty label).
    pub fn labels(&self, column: &str) -> CoreResult<Vec<String>> {
        let cast = self.column(column)?.cast(&DataType::String).map_err(table_error)?;
        let labels = cast.str().map_err(table_error)?;
        Ok(labels.iter().map(|v| v.unwrap_or("").to_string()).collect())
    }

    /// The measurements of `value` split by the `by` columns, in the order each group first
    /// appears (the order a person wrote the data in, kept on figures). Missing and not-a-number
    /// measurements are left out and counted. No `by`: one group with every value.
    pub fn groups(&self, value: &str, by: &[&str]) -> CoreResult<Vec<Group>> {
        let values = self.values(value)?;
        let keys: Vec<Vec<String>> = by.iter().map(|c| self.labels(c)).collect::<CoreResult<_>>()?;
        let mut order: Vec<Vec<String>> = Vec::new();
        let mut index: BTreeMap<Vec<String>, usize> = BTreeMap::new();
        let mut groups: Vec<Group> = Vec::new();
        for (row, v) in values.into_iter().enumerate() {
            let key: Vec<String> = keys.iter().map(|k| k[row].clone()).collect();
            let at = *index.entry(key.clone()).or_insert_with(|| {
                order.push(key.clone());
                groups.push(Group { key, values: Vec::new(), missing: 0 });
                groups.len() - 1
            });
            match v {
                Some(x) => groups[at].values.push(x),
                None => groups[at].missing += 1,
            }
        }
        Ok(groups)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn example() -> Table {
        Table::from_columns(vec![
            ("condition", ColumnData::Text(["ko", "wt", "ko", "wt", "ko"].map(String::from).to_vec())),
            ("rate", ColumnData::F64(vec![1.0, 2.0, f64::NAN, 4.0, 5.0])),
        ])
        .unwrap()
    }

    #[test]
    fn groups_keep_their_first_order_and_count_what_is_missing() {
        let groups = example().groups("rate", &["condition"]).unwrap();
        assert_eq!(groups.iter().map(Group::label).collect::<Vec<_>>(), ["ko", "wt"]);
        assert_eq!(groups[0].values, [1.0, 5.0]);
        assert_eq!(groups[0].missing, 1);
        assert_eq!(groups[1].values, [2.0, 4.0]);
        let all = example().groups("rate", &[]).unwrap();
        assert_eq!((all.len(), all[0].values.len()), (1, 4));
    }

    #[test]
    fn roles_units_and_labels() {
        let mut table = example();
        table.set_meta("rate", ColumnMeta { role: Role::Measure, unit: Some("Hz".into()), label: None }).unwrap();
        assert_eq!(table.axis_label("rate"), "rate (Hz)");
        assert_eq!(table.with_role(Role::Measure), ["rate"]);
        assert!(table.set_meta("nope", ColumnMeta::default()).is_err());
        assert!(table.values("nope").is_err());
        assert!(Table::from_columns(vec![("a", ColumnData::F64(vec![1.0])), ("b", ColumnData::U64(vec![]))]).is_err());
    }
}
