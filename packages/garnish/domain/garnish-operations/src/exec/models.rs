//! Relationships and fitted curves: correlation, regression, polynomial and curve fits.

use garnish_core::{ColumnData, Table};
use garnish_ops::correlation;
use garnish_ops::curve_fit::{CurveFitOptions, CurveModel, curve_fit_model, poly_fit};
use garnish_ops::dist::Alternative;

use super::common::{Params, err, rows, table};
use crate::OpOutput;
use crate::params::{i64_param, str_param};

/// The ops of this file.
pub(super) const OPS: &[&str] =
    &["garnish:correlation", "garnish:linear_regression", "garnish:poly_fit", "garnish:curve_fit"];

pub(super) fn run(op_id: &str, p: &Params, t: &Table) -> Result<OpOutput, String> {
    match op_id {
        "garnish:correlation" | "garnish:linear_regression" | "garnish:poly_fit" | "garnish:curve_fit" => {
            let (xc, yc) = (str_param(p, "x", "x"), str_param(p, "y", "y"));
            let (xv, yv) = (t.values(xc).map_err(err)?, t.values(yc).map_err(err)?);
            let (xs, ys): (Vec<f64>, Vec<f64>) = xv.into_iter().zip(yv).filter_map(|(a, b)| Some((a?, b?))).unzip();
            match op_id {
                "garnish:correlation" => {
                    let r = match str_param(p, "method", "pearson") {
                        "spearman" => correlation::spearman(&xs, &ys, Alternative::TwoSided),
                        _ => correlation::pearson(&xs, &ys, Alternative::TwoSided, 0.95),
                    };
                    rows(&[(format!("{xc} vs {yc}"), r.map_err(err)?)])
                }
                "garnish:linear_regression" => {
                    let r = correlation::linear_regression(&xs, &ys).map_err(err)?;
                    table(vec![
                        ("slope", ColumnData::F64(vec![r.slope])),
                        ("intercept", ColumnData::F64(vec![r.intercept])),
                        ("slope_se", ColumnData::F64(vec![r.slope_se])),
                        ("intercept_se", ColumnData::F64(vec![r.intercept_se])),
                        ("r", ColumnData::F64(vec![r.r])),
                        ("r_squared", ColumnData::F64(vec![r.r_squared])),
                        ("p_value", ColumnData::F64(vec![r.p_value])),
                        ("n", ColumnData::F64(vec![r.n as f64])),
                    ])
                }
                "garnish:poly_fit" => {
                    let degree = i64_param(p, "degree", 2).clamp(1, 10) as usize;
                    let fit = poly_fit(&xs, &ys, degree).map_err(err)?;
                    fit_table((0..=degree).map(|d| format!("x^{d}")).collect(), &fit)
                }
                _ => {
                    let (model, names, initial) = curve_start(str_param(p, "model", "sigmoid_4pl"), &xs, &ys);
                    let fit = curve_fit_model(&xs, &ys, model, &initial, CurveFitOptions::default()).map_err(err)?;
                    fit_table(names.into_iter().map(String::from).collect(), &fit)
                }
            }
        }
        other => Err(format!("unknown garnish op `{other}`")),
    }
}

/// A fit's parameters with their standard errors, and its quality.
fn fit_table(names: Vec<String>, fit: &garnish_ops::curve_fit::FitResult) -> Result<OpOutput, String> {
    let n = fit.params.len();
    table(vec![
        ("parameter", ColumnData::Text(names.into_iter().take(n).collect())),
        ("estimate", ColumnData::F64(fit.params.clone())),
        ("se", ColumnData::F64(fit.param_se.clone())),
        ("r_squared", ColumnData::F64(vec![fit.r_squared; n])),
        ("rmse", ColumnData::F64(vec![fit.rmse; n])),
        ("converged", ColumnData::F64(vec![if fit.converged { 1.0 } else { 0.0 }; n])),
    ])
}

/// A curve model, its parameters' names and starting values read off the data.
fn curve_start(model: &str, xs: &[f64], ys: &[f64]) -> (CurveModel, Vec<&'static str>, Vec<f64>) {
    let (ymin, ymax) = ys.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), &y| (a.min(y), b.max(y)));
    let mut sx = xs.to_vec();
    sx.sort_by(f64::total_cmp);
    let xmid = sx.get(sx.len() / 2).copied().unwrap_or(1.0);
    let xspread = (sx.last().copied().unwrap_or(1.0) - sx.first().copied().unwrap_or(0.0)).abs().max(1e-9);
    let x_at_max = xs.iter().zip(ys).max_by(|a, b| a.1.total_cmp(b.1)).map(|p| *p.0).unwrap_or(xmid);
    match model {
        "exponential" => {
            (CurveModel::Exponential, vec!["a", "b", "c"], vec![(ymax - ymin).max(1e-9), 1.0 / xspread, ymin])
        }
        "gaussian" => {
            (CurveModel::Gaussian, vec!["a", "mu", "sigma", "c"], vec![ymax - ymin, x_at_max, xspread / 4.0, ymin])
        }
        "michaelis_menten" => (CurveModel::MichaelisMenten, vec!["v_max", "k_m"], vec![ymax, xmid.abs().max(1e-9)]),
        _ => {
            (CurveModel::Sigmoid4Pl, vec!["bottom", "top", "ec50", "hill"], vec![ymin, ymax, xmid.abs().max(1e-9), 1.0])
        }
    }
}
