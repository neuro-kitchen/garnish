//! Curve fitting: polynomial least squares and Levenberg–Marquardt nonlinear least squares with
//! common scientific models (exponential decay/growth, 4-parameter logistic / Hill sigmoid,
//! Gaussian peak, Michaelis–Menten saturation).

use serde::{Deserialize, Serialize};

use crate::{OpsError, OpsResult};

/// Fitted curve result: parameters, standard errors, goodness of fit, and residuals.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FitResult {
    pub params: Vec<f64>,
    pub param_se: Vec<f64>,
    pub r_squared: f64,
    pub rmse: f64,
    pub residuals: Vec<f64>,
    pub iterations: usize,
    pub converged: bool,
}

/// Settings for Levenberg–Marquardt nonlinear least squares.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct CurveFitOptions {
    pub max_iterations: usize,
    pub tolerance: f64,
    pub initial_lambda: f64,
    pub finite_diff_step: f64,
}

impl Default for CurveFitOptions {
    fn default() -> Self {
        Self { max_iterations: 200, tolerance: 1e-8, initial_lambda: 1e-3, finite_diff_step: 1e-6 }
    }
}

/// Built-in parametric curves common in neuroscience and biology.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CurveModel {
    /// $y = a e^{b x} + c$, params `[a, b, c]`.
    Exponential,
    /// Four-parameter logistic / Hill curve: $y = bottom + (top - bottom) / (1 + (x / ec50)^{-hill})$,
    /// params `[bottom, top, ec50, hill]`.
    Sigmoid4Pl,
    /// $y = a \exp(-(x - \mu)^2 / (2 \sigma^2)) + c$, params `[a, mu, sigma, c]`.
    Gaussian,
    /// $y = v_{\max} x / (k_m + x)$, params `[v_max, k_m]`.
    MichaelisMenten,
}

impl CurveModel {
    pub fn eval(self, x: f64, p: &[f64]) -> f64 {
        match self {
            Self::Exponential => p[0] * (p[1] * x).exp() + p[2],
            Self::Sigmoid4Pl => {
                let ratio = (x / p[2]).max(1e-12);
                p[0] + (p[1] - p[0]) / (1.0 + ratio.powf(-p[3]))
            }
            Self::Gaussian => p[0] * (-0.5 * ((x - p[1]) / p[2]).powi(2)).exp() + p[3],
            Self::MichaelisMenten => p[0] * x / (p[1] + x),
        }
    }

    pub fn param_count(self) -> usize {
        match self {
            Self::Exponential => 3,
            Self::Sigmoid4Pl => 4,
            Self::Gaussian => 4,
            Self::MichaelisMenten => 2,
        }
    }
}

/// Solve $A x = b$ via Gaussian elimination with partial pivoting; returns `None` if singular.
fn solve_linear(mut a: Vec<Vec<f64>>, mut b: Vec<f64>) -> Option<Vec<f64>> {
    let n = b.len();
    for col in 0..n {
        let mut pivot = col;
        let mut max_val = a[col][col].abs();
        for row in (col + 1)..n {
            if a[row][col].abs() > max_val {
                max_val = a[row][col].abs();
                pivot = row;
            }
        }
        if max_val < 1e-14 || !max_val.is_finite() {
            return None;
        }
        a.swap(col, pivot);
        b.swap(col, pivot);
        let diag = a[col][col];
        for row in (col + 1)..n {
            let factor = a[row][col] / diag;
            for k in col..n {
                a[row][k] -= factor * a[col][k];
            }
            b[row] -= factor * b[col];
        }
    }
    let mut x = vec![0.0; n];
    for i in (0..n).rev() {
        let mut s = b[i];
        for j in (i + 1)..n {
            s -= a[i][j] * x[j];
        }
        x[i] = s / a[i][i];
    }
    Some(x)
}

fn invert_matrix(a: &[Vec<f64>]) -> Option<Vec<Vec<f64>>> {
    let n = a.len();
    let mut inv = vec![vec![0.0; n]; n];
    for col in 0..n {
        let mut e = vec![0.0; n];
        e[col] = 1.0;
        let sol = solve_linear(a.to_vec(), e)?;
        for row in 0..n {
            inv[row][col] = sol[row];
        }
    }
    Some(inv)
}

fn fit_metrics(y: &[f64], residuals: &[f64]) -> (f64, f64) {
    let n = y.len() as f64;
    let mean_y = y.iter().sum::<f64>() / n;
    let ss_tot: f64 = y.iter().map(|v| (v - mean_y).powi(2)).sum();
    let ss_res: f64 = residuals.iter().map(|r| r * r).sum();
    let r_squared = if ss_tot > 0.0 { 1.0 - ss_res / ss_tot } else { 1.0 };
    let rmse = (ss_res / n).sqrt();
    (r_squared, rmse)
}

/// Polynomial least squares fit $y \approx c_0 + c_1 x + \dots + c_d x^d$.
pub fn poly_fit(x: &[f64], y: &[f64], degree: usize) -> OpsResult<FitResult> {
    if x.len() != y.len() {
        return Err(OpsError::Parameter {
            op: "poly_fit",
            message: format!("x ({}) and y ({}) must have equal length", x.len(), y.len()),
        });
    }
    let p = degree + 1;
    if x.len() < p {
        return Err(OpsError::TooFew { op: "poly_fit", need: p, got: x.len() });
    }
    let mut ata = vec![vec![0.0; p]; p];
    let mut aty = vec![0.0; p];
    for (&xi, &yi) in x.iter().zip(y) {
        let mut powers = vec![1.0; p];
        for j in 1..p {
            powers[j] = powers[j - 1] * xi;
        }
        for i in 0..p {
            aty[i] += powers[i] * yi;
            for j in 0..p {
                ata[i][j] += powers[i] * powers[j];
            }
        }
    }
    let params = solve_linear(ata.clone(), aty)
        .ok_or_else(|| OpsError::Parameter { op: "poly_fit", message: "singular design matrix".into() })?;
    let residuals: Vec<f64> = x
        .iter()
        .zip(y)
        .map(|(&xi, &yi)| {
            let mut pred = 0.0;
            let mut pow = 1.0;
            for &c in &params {
                pred += c * pow;
                pow *= xi;
            }
            yi - pred
        })
        .collect();
    let (r_squared, rmse) = fit_metrics(y, &residuals);
    let ss_res: f64 = residuals.iter().map(|r| r * r).sum();
    let dof = (x.len() - p).max(1) as f64;
    let s2 = ss_res / dof;
    let param_se = match invert_matrix(&ata) {
        Some(inv) => (0..p).map(|i| (inv[i][i].max(0.0) * s2).sqrt()).collect(),
        None => vec![f64::NAN; p],
    };
    Ok(FitResult { params, param_se, r_squared, rmse, residuals, iterations: 1, converged: true })
}

/// Nonlinear least squares via Levenberg–Marquardt for any user-supplied model `f(x, params)`.
pub fn curve_fit_fn<F>(
    x: &[f64],
    y: &[f64],
    initial: &[f64],
    f: F,
    options: CurveFitOptions,
) -> OpsResult<FitResult>
where
    F: Fn(f64, &[f64]) -> f64,
{
    if x.len() != y.len() {
        return Err(OpsError::Parameter {
            op: "curve_fit",
            message: format!("x ({}) and y ({}) must have equal length", x.len(), y.len()),
        });
    }
    let p = initial.len();
    if p == 0 {
        return Err(OpsError::Parameter { op: "curve_fit", message: "at least one parameter required".into() });
    }
    if x.len() < p {
        return Err(OpsError::TooFew { op: "curve_fit", need: p, got: x.len() });
    }
    let mut params = initial.to_vec();
    let mut lambda = options.initial_lambda;
    let eval_residuals = |theta: &[f64]| -> Vec<f64> {
        x.iter().zip(y).map(|(&xi, &yi)| yi - f(xi, theta)).collect()
    };
    let mut residuals = eval_residuals(&params);
    let mut cost: f64 = residuals.iter().map(|r| r * r).sum();
    let mut converged = false;
    let mut iterations = 0;

    for iter in 0..options.max_iterations {
        iterations = iter + 1;
        // Finite-difference Jacobian J[i][j] = d f(x_i, theta) / d theta_j
        let mut jtj = vec![vec![0.0; p]; p];
        let mut jtr = vec![0.0; p];
        let mut jac_cols = vec![vec![0.0; x.len()]; p];
        for j in 0..p {
            let h = options.finite_diff_step * params[j].abs().max(1.0);
            let mut perturbed = params.clone();
            perturbed[j] += h;
            for (i, &xi) in x.iter().enumerate() {
                jac_cols[j][i] = (f(xi, &perturbed) - f(xi, &params)) / h;
            }
        }
        for a in 0..p {
            for (i, &ri) in residuals.iter().enumerate() {
                jtr[a] += jac_cols[a][i] * ri;
            }
            for b in a..p {
                let mut dot = 0.0;
                for i in 0..x.len() {
                    dot += jac_cols[a][i] * jac_cols[b][i];
                }
                jtj[a][b] = dot;
                jtj[b][a] = dot;
            }
        }
        let mut damped = jtj.clone();
        for a in 0..p {
            damped[a][a] += lambda * damped[a][a].max(1e-6);
        }
        let Some(step) = solve_linear(damped, jtr) else {
            lambda *= 10.0;
            continue;
        };
        let candidate: Vec<f64> = params.iter().zip(&step).map(|(a, b)| a + b).collect();
        let cand_res = eval_residuals(&candidate);
        let cand_cost: f64 = cand_res.iter().map(|r| r * r).sum();
        if cand_cost < cost && cand_cost.is_finite() {
            let step_norm = step.iter().map(|s| s * s).sum::<f64>().sqrt();
            let param_norm = params.iter().map(|v| v * v).sum::<f64>().sqrt().max(1.0);
            let rel_cost = (cost - cand_cost) / cost.max(1e-15);
            params = candidate;
            residuals = cand_res;
            cost = cand_cost;
            lambda = (lambda * 0.3).max(1e-12);
            if step_norm / param_norm < options.tolerance || rel_cost < options.tolerance {
                converged = true;
                break;
            }
        } else {
            lambda = (lambda * 5.0).min(1e12);
        }
    }

    // Standard errors at final params
    let mut jtj = vec![vec![0.0; p]; p];
    let mut jac_cols = vec![vec![0.0; x.len()]; p];
    for j in 0..p {
        let h = options.finite_diff_step * params[j].abs().max(1.0);
        let mut perturbed = params.clone();
        perturbed[j] += h;
        for (i, &xi) in x.iter().enumerate() {
            jac_cols[j][i] = (f(xi, &perturbed) - f(xi, &params)) / h;
        }
    }
    for a in 0..p {
        for b in a..p {
            let dot: f64 = (0..x.len()).map(|i| jac_cols[a][i] * jac_cols[b][i]).sum();
            jtj[a][b] = dot;
            jtj[b][a] = dot;
        }
    }
    let dof = (x.len() - p).max(1) as f64;
    let s2 = cost / dof;
    let param_se = match invert_matrix(&jtj) {
        Some(inv) => (0..p).map(|i| (inv[i][i].max(0.0) * s2).sqrt()).collect(),
        None => vec![f64::NAN; p],
    };
    let (r_squared, rmse) = fit_metrics(y, &residuals);
    Ok(FitResult { params, param_se, r_squared, rmse, residuals, iterations, converged })
}

/// Fit one of the built-in [`CurveModel`] families to `(x, y)`.
pub fn curve_fit_model(
    x: &[f64],
    y: &[f64],
    model: CurveModel,
    initial: &[f64],
    options: CurveFitOptions,
) -> OpsResult<FitResult> {
    if initial.len() != model.param_count() {
        return Err(OpsError::Parameter {
            op: "curve_fit_model",
            message: format!("{model:?} needs {} parameters, got {}", model.param_count(), initial.len()),
        });
    }
    curve_fit_fn(x, y, initial, |xi, p| model.eval(xi, p), options)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn poly_and_exponential_fits_recover_parameters() {
        let x: Vec<f64> = (0..20).map(|i| i as f64 * 0.5).collect();
        let y_poly: Vec<f64> = x.iter().map(|&t| 1.5 - 2.0 * t + 0.5 * t * t).collect();
        let fit = poly_fit(&x, &y_poly, 2).unwrap();
        assert!((fit.params[0] - 1.5).abs() < 1e-8);
        assert!((fit.params[1] + 2.0).abs() < 1e-8);
        assert!((fit.params[2] - 0.5).abs() < 1e-8);
        assert!(fit.r_squared > 0.999_999);

        let y_exp: Vec<f64> = x.iter().map(|&t| 4.0 * (-0.3 * t).exp() + 1.0).collect();
        let exp_fit = curve_fit_model(&x, &y_exp, CurveModel::Exponential, &[3.0, -0.2, 0.5], Default::default()).unwrap();
        assert!(exp_fit.converged);
        assert!((exp_fit.params[0] - 4.0).abs() < 1e-4);
        assert!((exp_fit.params[1] + 0.3).abs() < 1e-4);
        assert!((exp_fit.params[2] - 1.0).abs() < 1e-4);
    }
}
