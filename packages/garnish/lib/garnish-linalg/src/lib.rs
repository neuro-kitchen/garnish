//! Device-resident linear algebra and dimensionality reduction for garnish, written once in CubeCL
//! (CUDA, wgpu, HIP, CPU through `kitchen-compute`).
//!
//! - [`core`]: typed device buffers, [`core::Scratch`], [`core::DeviceFloat`], reductions, layout
//!   transposes and scaling kernels.
//! - [`linalg`]: [`matmul`], [`covariance`], [`symmetric_eigen`], [`cholesky`], [`PcaModel`],
//!   [`TopComponents`], [`PpcaModel`], [`FastIcaModel`], and [`DeviceProjection`].

#[cfg(test)]
#[macro_use]
mod test_support;

pub mod core;
pub mod linalg;

pub use core::DeviceFloat;
pub use linalg::{
    cholesky, cholesky_solve, covariance, covariance_of_host, matmul, spd_inverse_logdet,
    symmetric_eigen, symmetric_eigen_batched, symmetric_eigen_cpu, symmetric_eigen_host,
    DeviceProjection, DeviceRows, EigenOptions, FastIcaModel, HostRows, IcaContrast, IndexedRows,
    MatrixView, PcaModel, PpcaModel, RowSource, SecondMomentAccumulator, SymmetricEigen,
    TopComponents, TopComponentsOptions,
};
