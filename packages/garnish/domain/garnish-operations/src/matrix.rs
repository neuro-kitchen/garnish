//! The numeric matrix the multivariate ops take, and running work on a compute device.

use std::collections::BTreeMap;

use garnish_core::compute::{ComputeTarget, ComputeTask};
use garnish_core::{ColumnData, Table};
use kitchen_contract::ParamValue;

use crate::params::{bool_param, parse_list, str_param};

/// The rows a matrix op uses: the chosen numeric columns (all numeric ones when none are named),
/// as `[rows, cols]` `f32`, only rows with every value present; standardised per column when
/// asked. Also which table rows they are.
pub(crate) struct Matrix {
    pub data: Vec<f32>,
    pub rows: usize,
    pub cols: usize,
    /// For every matrix row, its row in the table.
    pub at: Vec<usize>,
    /// The table's rows.
    pub height: usize,
}

pub(crate) fn matrix(table: &Table, params: &BTreeMap<String, ParamValue>) -> Result<Matrix, String> {
    let named = parse_list(str_param(params, "columns", ""));
    let names: Vec<String> = if named.is_empty() {
        table.names().into_iter().filter(|n| table.is_numeric(n)).collect()
    } else {
        named.iter().map(|s| s.to_string()).collect()
    };
    if names.is_empty() {
        return Err("no numeric columns to use".into());
    }
    let cols: Vec<Vec<Option<f64>>> =
        names.iter().map(|n| table.values(n).map_err(|e| e.to_string())).collect::<Result<_, _>>()?;
    let height = table.height();
    let at: Vec<usize> = (0..height).filter(|&r| cols.iter().all(|c| c[r].is_some())).collect();
    if at.len() < 2 {
        return Err(format!("only {} complete row(s) in {}", at.len(), names.join(", ")));
    }
    let mut scale: Vec<(f64, f64)> = vec![(0.0, 1.0); names.len()];
    if bool_param(params, "standardize", true) {
        for (j, c) in cols.iter().enumerate() {
            let v: Vec<f64> = at.iter().map(|&r| c[r].unwrap_or_default()).collect();
            let m = v.iter().sum::<f64>() / v.len() as f64;
            let sd = (v.iter().map(|x| (x - m).powi(2)).sum::<f64>() / (v.len() as f64 - 1.0).max(1.0)).sqrt();
            scale[j] = (m, if sd > 0.0 { sd } else { 1.0 });
        }
    }
    let mut data = Vec::with_capacity(at.len() * names.len());
    for &r in &at {
        for (j, c) in cols.iter().enumerate() {
            data.push(((c[r].unwrap_or_default() - scale[j].0) / scale[j].1) as f32);
        }
    }
    Ok(Matrix { data, rows: at.len(), cols: names.len(), at, height })
}

impl Matrix {
    /// The data feature-major (`[cols, rows]`), as the linear-algebra models take it.
    pub fn feature_major(&self) -> Vec<f32> {
        let mut out = vec![0.0_f32; self.data.len()];
        for r in 0..self.rows {
            for c in 0..self.cols {
                out[c * self.rows + r] = self.data[r * self.cols + c];
            }
        }
        out
    }

    /// A column of the table's height from one value per matrix row (missing elsewhere).
    pub fn spread(&self, values: impl IntoIterator<Item = f64>) -> Vec<f64> {
        let mut out = vec![f64::NAN; self.height];
        for (r, v) in self.at.iter().zip(values) {
            out[*r] = v;
        }
        out
    }

    /// A one-column label table (`cluster`), the table's height; negative labels (noise) missing.
    pub fn labels(&self, labels: impl IntoIterator<Item = i64>) -> Result<Table, String> {
        let col = self.spread(labels.into_iter().map(|l| if l < 0 { f64::NAN } else { l as f64 }));
        Table::from_columns(vec![("cluster", ColumnData::F64(col))]).map_err(|e| e.to_string())
    }
}

pub(crate) struct DeviceClosure<F>(pub F);
impl<T, F: FnOnce(garnish_core::compute::cubecl::prelude::Client) -> T> ComputeTask for DeviceClosure<F> {
    type Output = T;
    fn run(self, client: garnish_core::compute::cubecl::prelude::Client) -> T {
        (self.0)(client)
    }
}

pub(crate) fn on_device<T>(
    target: ComputeTarget,
    f: impl FnOnce(garnish_core::compute::cubecl::prelude::Client) -> T,
) -> Result<T, String> {
    target.run(DeviceClosure(f)).map_err(|e| e.to_string())
}
