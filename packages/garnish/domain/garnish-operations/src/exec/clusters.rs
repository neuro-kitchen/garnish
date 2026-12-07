//! Clusters of rows (GPU or CPU): one label per row, missing where a row had a missing value.

use garnish_core::Table;
use garnish_core::compute::ComputeTarget;
use kitchen_math::Math;
use kitchen_math::cluster::{
    self, DensityPeaksOptions, DevicePoints, EMeansOptions, GmmClusterer, GmmCovarianceKind, HdbscanOptions,
    KMeansOptions, KdeMergeOptions,
};

use super::common::Params;
use crate::OpOutput;
use crate::matrix::{matrix, on_device};
use crate::params::{f64_param, i64_param};

/// The ops of this file.
pub(super) const OPS: &[&str] = &[
    "garnish:kmeans",
    "garnish:emeans",
    "garnish:gmm",
    "garnish:hdbscan",
    "garnish:density_peaks",
    "garnish:kde_merge",
];

pub(super) fn run(op_id: &str, p: &Params, t: &Table, target: ComputeTarget) -> Result<OpOutput, String> {
    match op_id {
        "garnish:kmeans" => {
            let m = matrix(t, p)?;
            let (k, seed) = (i64_param(p, "k", 3).max(1) as usize, i64_param(p, "seed", 0).max(0) as u64);
            let (data, n, d) = (m.data.clone(), m.rows, m.cols);
            let res = on_device(target, move |c| {
                let math = Math::new(c);
                let points = DevicePoints::from_host(&math, &data, n, d)?;
                cluster::kmeans(&math, &points, k.min(n), &KMeansOptions { seed, ..Default::default() })
            })?
            .map_err(|e| e.to_string())?;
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
            let res = on_device(target, move |c| {
                let math = Math::new(c);
                let points = DevicePoints::from_host(&math, &data, n, d)?;
                cluster::emeans(&math, &points, k.min(n), &options)
            })?
            .map_err(|e| e.to_string())?;
            Ok(OpOutput::Table(m.labels(res.kmeans.labels.into_iter().map(|l| l as i64))?))
        }
        "garnish:gmm" => {
            let m = matrix(t, p)?;
            let k_min = i64_param(p, "k_min", 1).max(1) as usize;
            let k_max = (i64_param(p, "k_max", 6).max(1) as usize).max(k_min);
            let (data, n, d) = (m.data.clone(), m.rows, m.cols);
            let res = on_device(target, move |c| {
                let clusterer = GmmClusterer::new(k_min, k_max.min(n), GmmCovarianceKind::Full);
                cluster::gmm(&Math::new(c), &data, n, d, &clusterer, None)
            })?
            .map_err(|e| e.to_string())?;
            Ok(OpOutput::Table(m.labels(res.labels.into_iter().map(i64::from))?))
        }
        "garnish:hdbscan" => {
            let m = matrix(t, p)?;
            let min_cluster_size = i64_param(p, "min_cluster_size", 5).max(2) as usize;
            let (data, n, d) = (m.data.clone(), m.rows, m.cols);
            let labels = on_device(target, move |c| {
                let math = Math::new(c);
                let points = DevicePoints::from_host(&math, &data, n, d)?;
                cluster::hdbscan(&math, &points, &HdbscanOptions { min_cluster_size, ..Default::default() })
            })?
            .map_err(|e| e.to_string())?;
            Ok(OpOutput::Table(m.labels(labels.into_iter().map(i64::from))?))
        }
        "garnish:density_peaks" => {
            let m = matrix(t, p)?;
            let options =
                DensityPeaksOptions::new(f64_param(p, "cutoff", 1.0) as f32, i64_param(p, "k", 3).max(1) as usize);
            let res = cluster::density_peaks(&m.data, m.rows, m.cols, &options).map_err(|e| e.to_string())?;
            Ok(OpOutput::Table(m.labels(res.labels.into_iter().map(|l| l as i64))?))
        }
        "garnish:kde_merge" => {
            let m = matrix(t, p)?;
            let mut options = KdeMergeOptions::new(i64_param(p, "initial_k", 12).max(2) as usize);
            options.dip_threshold = f64_param(p, "dip_threshold", 1.5) as f32;
            options.min_cluster_size = i64_param(p, "min_cluster_size", 5).max(1) as usize;
            let res = cluster::kde_merge(&m.data, m.rows, m.cols, &options).map_err(|e| e.to_string())?;
            Ok(OpOutput::Table(m.labels(res.labels.into_iter().map(i64::from))?))
        }
        other => Err(format!("unknown garnish op `{other}`")),
    }
}
