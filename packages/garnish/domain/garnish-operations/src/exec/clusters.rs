//! Clusters of rows (GPU or CPU): one label per row, missing where a row had a missing value.

use garnish_cluster::{
    DensityPeaksOptions, EMeansOptions, HdbscanOptions, KMeansOptions, KdeMergeOptions, cluster_density_peaks,
    cluster_emeans, cluster_gmm_bic, cluster_hdbscan, cluster_kde_merge, cluster_kmeans,
};
use garnish_core::Table;
use garnish_core::compute::ComputeTarget;

use super::common::Params;
use crate::OpOutput;
use crate::matrix::{matrix, on_device};
use crate::params::{f64_param, i64_param};

/// The ops of this file.
pub(super) const OPS: &[&str] = &["garnish:kmeans", "garnish:emeans", "garnish:gmm", "garnish:hdbscan", "garnish:density_peaks", "garnish:kde_merge"];

pub(super) fn run(op_id: &str, p: &Params, t: &Table, target: ComputeTarget) -> Result<OpOutput, String> {
    match op_id {
        "garnish:kmeans" => {
            let m = matrix(t, p)?;
            let (k, seed) = (i64_param(p, "k", 3).max(1) as usize, i64_param(p, "seed", 0).max(0) as u64);
            let (data, n, d) = (m.data.clone(), m.rows, m.cols);
            let res = on_device(target, move |c| {
                cluster_kmeans(&c, &data, n, d, k.min(n), &KMeansOptions { seed, ..Default::default() })
            })?;
            Ok(OpOutput::Table(m.labels(res.labels.into_iter().map(|l| l as i64))?))
        }
        "garnish:emeans" => {
            let m = matrix(t, p)?;
            let k = i64_param(p, "k", 3).max(1) as usize;
            let options = EMeansOptions {
                epochs: f64_param(p, "epochs", 1.0),
                seed: i64_param(p, "seed", 0).max(0) as u64,
                ..Default::default()
            };
            let (data, n, d) = (m.data.clone(), m.rows, m.cols);
            let res = on_device(target, move |c| cluster_emeans(&c, &data, n, d, k.min(n), &options))?;
            Ok(OpOutput::Table(m.labels(res.kmeans.labels.into_iter().map(|l| l as i64))?))
        }
        "garnish:gmm" => {
            let m = matrix(t, p)?;
            let k_min = i64_param(p, "k_min", 1).max(1) as usize;
            let k_max = (i64_param(p, "k_max", 6).max(1) as usize).max(k_min);
            let (data, n, d) = (m.data.clone(), m.rows, m.cols);
            let res = on_device(target, move |c| cluster_gmm_bic(&c, &data, n, d, k_min, k_max.min(n)))?;
            Ok(OpOutput::Table(m.labels(res.labels.into_iter().map(i64::from))?))
        }
        "garnish:hdbscan" => {
            let m = matrix(t, p)?;
            let min_cluster_size = i64_param(p, "min_cluster_size", 5).max(2) as usize;
            let (data, n, d) = (m.data.clone(), m.rows, m.cols);
            let labels = on_device(target, move |c| {
                cluster_hdbscan(&c, &data, n, d, &HdbscanOptions { min_cluster_size, ..Default::default() })
            })?;
            Ok(OpOutput::Table(m.labels(labels.into_iter().map(i64::from))?))
        }
        "garnish:density_peaks" => {
            let m = matrix(t, p)?;
            let options =
                DensityPeaksOptions::new(f64_param(p, "cutoff", 1.0) as f32, i64_param(p, "k", 3).max(1) as usize);
            let res = cluster_density_peaks(&m.data, m.rows, m.cols, &options);
            Ok(OpOutput::Table(m.labels(res.labels.into_iter().map(|l| l as i64))?))
        }
        "garnish:kde_merge" => {
            let m = matrix(t, p)?;
            let mut options = KdeMergeOptions::new(i64_param(p, "initial_k", 12).max(2) as usize);
            options.dip_threshold = f64_param(p, "dip_threshold", 1.5) as f32;
            options.min_cluster_size = i64_param(p, "min_cluster_size", 5).max(1) as usize;
            let res = cluster_kde_merge(&m.data, m.rows, m.cols, &options);
            Ok(OpOutput::Table(m.labels(res.labels.into_iter().map(i64::from))?))
        }
        other => Err(format!("unknown garnish op `{other}`")),
    }
}
