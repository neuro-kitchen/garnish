//! Clusters and reductions (GPU or CPU).

use kitchen_contract::ParamSpec;

use super::params::*;
use super::{OpDef, def};
use crate::Kind::*;

pub(super) fn defs() -> Vec<OpDef> {
    let t = garnish_model::PortType::Table;
    vec![
        def(
            "garnish:kmeans",
            "k-means",
            Cluster,
            "k round clusters (GPU or CPU)",
            t,
            vec![columns(), ParamSpec::integer("k", 3).range(1.0, 256.0), standardize(), seed()],
            include_str!("../../docs/kmeans.md"),
        ),
        def(
            "garnish:emeans",
            "E-Means",
            Cluster,
            "k clusters by mini-batch epochs, with revival (GPU or CPU)",
            t,
            vec![
                columns(),
                ParamSpec::integer("k", 3).range(1.0, 4096.0),
                ParamSpec::number("epochs", 1.0).range(0.1, 100.0),
                standardize(),
                seed(),
            ],
            include_str!("../../docs/emeans.md"),
        ),
        def(
            "garnish:gmm",
            "Gaussian mixture",
            Cluster,
            "Gaussian components, k chosen by BIC (GPU or CPU)",
            t,
            vec![
                columns(),
                ParamSpec::integer("k_min", 1).range(1.0, 64.0),
                ParamSpec::integer("k_max", 6).range(1.0, 64.0),
                standardize(),
            ],
            include_str!("../../docs/gmm.md"),
        ),
        def(
            "garnish:hdbscan",
            "HDBSCAN",
            Cluster,
            "Dense clusters of any shape, noise left out (GPU or CPU)",
            t,
            vec![columns(), ParamSpec::integer("min_cluster_size", 5).range(2.0, 10_000.0), standardize()],
            include_str!("../../docs/hdbscan.md"),
        ),
        def(
            "garnish:density_peaks",
            "Density peaks",
            Cluster,
            "Centres dense and far from denser points",
            t,
            vec![
                columns(),
                ParamSpec::integer("k", 3).range(1.0, 256.0),
                ParamSpec::number("cutoff", 1.0).range(1e-6, 1e6),
                standardize(),
            ],
            include_str!("../../docs/density_peaks.md"),
        ),
        def(
            "garnish:kde_merge",
            "KDE merge",
            Cluster,
            "k-means over-clustering merged where no density dip separates",
            t,
            vec![
                columns(),
                ParamSpec::integer("initial_k", 12).range(2.0, 512.0),
                ParamSpec::number("dip_threshold", 1.5).range(0.0, 100.0),
                ParamSpec::integer("min_cluster_size", 5).range(1.0, 100_000.0),
                standardize(),
            ],
            include_str!("../../docs/kde_merge.md"),
        ),
        def(
            "garnish:pca",
            "PCA",
            Reduce,
            "Principal components of numeric columns (GPU or CPU)",
            t,
            vec![columns(), ParamSpec::integer("components", 2).range(1.0, 64.0), standardize()],
            include_str!("../../docs/pca.md"),
        ),
        def(
            "garnish:ppca",
            "Probabilistic PCA",
            Reduce,
            "PCA with a noise model (GPU or CPU)",
            t,
            vec![columns(), ParamSpec::integer("components", 2).range(1.0, 64.0), standardize()],
            include_str!("../../docs/ppca.md"),
        ),
        def(
            "garnish:ica",
            "ICA",
            Reduce,
            "Independent components, FastICA (GPU or CPU)",
            t,
            vec![
                columns(),
                ParamSpec::integer("components", 2).range(1.0, 64.0),
                ParamSpec::choice("contrast", &["logcosh", "cube", "skew"]),
                standardize(),
            ],
            include_str!("../../docs/ica.md"),
        ),
    ]
}
