//! Device-resident clustering and density estimation for garnish on CubeCL (CUDA, wgpu, HIP, CPU
//! through `kitchen-compute`): k-means, E-Means, HDBSCAN, Gaussian Mixture Models (with BIC
//! selection), Louvain bipartite graph clustering & k-NN, density peaks, KDE dip-test merging,
//! device point clouds, and subsampling.

pub mod bipartite;
pub mod density_peaks;
pub mod emeans;
pub mod gmm;
pub mod hdbscan;
pub mod kde_merge;
pub mod kernels;
pub mod kmeans;
pub mod points;
pub mod subsample;

pub use bipartite::{
    execute_bipartite_clustering, execute_nearest_neighbours, BipartiteClustering, BipartiteOptions,
};
pub use density_peaks::{cluster_density_peaks, DensityPeaksOptions, DensityPeaksResult};
pub use emeans::{
    cluster_emeans, emeans_recipe, execute_emeans, execute_emeans_with_progress, BatchLaw,
    EMeansInit, EMeansOptions, EMeansRecipe, EMeansResult,
};
pub use gmm::{cluster_gmm_bic, GmmClusterer, GmmCovarianceKind, GmmResult};
pub use hdbscan::{
    cluster_hdbscan, cluster_hdbscan_progress_total, execute_hdbscan, execute_hdbscan_with_progress,
    HdbscanOptions, DEFAULT_MIN_CLUSTER_SIZE,
};
pub use kde_merge::{
    cluster_kde_merge, KdeMergeOptions, KdeMergeResult, DEFAULT_DIP_THRESHOLD,
    DEFAULT_KDE_MIN_CLUSTER_SIZE,
};
pub use kmeans::{
    cluster_kmeans, execute_cluster_sums, execute_kmeans, execute_kmeans_with_progress,
    KMeansOptions, KMeansResult,
};
pub use points::DevicePoints;
pub use subsample::{subsample_peaks, SubsampleOptions};
