//! Reductions (GPU or CPU): PCA, probabilistic PCA and ICA, one score column per component.

use garnish_core::compute::ComputeTarget;
use garnish_core::{ColumnData, Table};
use kitchen_math::linalg::{FastIcaModel, IcaContrast, PcaModel, PpcaModel};

use super::common::{Params, table};
use crate::OpOutput;
use crate::matrix::{matrix, on_device};
use crate::params::{i64_param, str_param};

/// The ops of this file.
pub(super) const OPS: &[&str] = &["garnish:pca", "garnish:ppca", "garnish:ica"];

pub(super) fn run(op_id: &str, p: &Params, t: &Table, target: ComputeTarget) -> Result<OpOutput, String> {
    match op_id {
        "garnish:pca" | "garnish:ppca" | "garnish:ica" => {
            let m = matrix(t, p)?;
            let k = (i64_param(p, "components", 2).max(1) as usize).min(m.cols);
            let fm = m.feature_major();
            let (n, d) = (m.rows, m.cols);
            let (prefix, scores) = match op_id {
                "garnish:pca" => {
                    ("PC", on_device(target, move |c| PcaModel::fit::<f32>(&c, &fm, d, n, k).project_cpu(&fm, d, n))?)
                }
                "garnish:ppca" => {
                    ("PPC", on_device(target, move |c| PpcaModel::fit::<f32>(&c, &fm, d, n, k).project_cpu(&fm, d, n))?)
                }
                _ => {
                    let contrast = match str_param(p, "contrast", "logcosh") {
                        "cube" => IcaContrast::Cube,
                        "skew" => IcaContrast::Skew,
                        _ => IcaContrast::LogCosh,
                    };
                    (
                        "IC",
                        on_device(target, move |c| {
                            FastIcaModel::fit::<f32>(&c, &fm, d, n, k, contrast, 400, 1e-4).transform_cpu(&fm, d, n)
                        })?,
                    )
                }
            };
            let comps = scores.len() / n.max(1);
            let named: Vec<(String, ColumnData)> = (0..comps.min(k))
                .map(|j| {
                    (format!("{prefix}{}", j + 1), ColumnData::F64(m.spread((0..n).map(|r| scores[j * n + r] as f64))))
                })
                .collect();
            table(named.iter().map(|(a, b)| (a.as_str(), b.clone())).collect())
        }
        other => Err(format!("unknown garnish op `{other}`")),
    }
}
