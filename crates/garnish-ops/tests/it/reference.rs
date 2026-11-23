//! Every statistic against SciPy's and statsmodels' values for the same data
//! (`tests/fixtures/reference.json`, written by `make_reference.py`). Relative tolerance 1e-9: the
//! formulas are the same, only the floating-point order differs.

use garnish_ops::anova::one_way;
use garnish_ops::corrections::{Correction, adjust};
use garnish_ops::correlation::{linear_regression, pearson, spearman};
use garnish_ops::describe::{Describe, summarize};
use garnish_ops::dist::Alternative;
use garnish_ops::nonparametric::{kruskal_wallis, mann_whitney, wilcoxon};
use garnish_ops::result::TestResult;
use garnish_ops::ttest::{TTest, one_sample, paired, two_sample};
use serde_json::Value;

fn reference() -> Value {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/reference.json");
    serde_json::from_str(&std::fs::read_to_string(path).expect("run tests/fixtures/make_reference.py")).expect("JSON")
}

fn data(r: &Value, name: &str) -> Vec<f64> {
    r["data"][name].as_array().unwrap().iter().map(|v| v.as_f64().unwrap()).collect()
}

/// `got` equals `expected` to 1e-9 relative (1e-12 absolute near 0); `null` expects an infinity.
fn close(got: f64, expected: &Value, what: &str) {
    match expected.as_f64() {
        None => assert!(got.is_infinite(), "{what}: expected an infinite bound, got {got}"),
        Some(e) => {
            let tolerance = 1e-9 * e.abs().max(1e-3);
            assert!((got - e).abs() <= tolerance, "{what}: got {got}, SciPy {e}");
        }
    }
}

const ALTERNATIVES: [(&str, Alternative); 3] =
    [("two-sided", Alternative::TwoSided), ("less", Alternative::Less), ("greater", Alternative::Greater)];

fn check_t(result: &TestResult, expected: &Value, what: &str) {
    close(result.statistic, &expected["statistic"], &format!("{what} t"));
    close(result.df.unwrap(), &expected["df"], &format!("{what} df"));
    close(result.p_value, &expected["p_value"], &format!("{what} p"));
    close(result.estimate.unwrap(), &expected["estimate"], &format!("{what} estimate"));
    let (lo, hi) = result.ci.unwrap();
    close(lo, &expected["ci_low"], &format!("{what} ci low"));
    close(hi, &expected["ci_high"], &format!("{what} ci high"));
}

#[test]
fn descriptive_statistics() {
    let r = reference();
    for name in ["a", "b"] {
        let s = summarize(&data(&r, name), 0, Describe::default()).unwrap();
        let e = &r["describe"][name];
        for (got, key) in [
            (s.mean, "mean"),
            (s.sd, "sd"),
            (s.sem, "sem"),
            (s.ci_low, "ci_low"),
            (s.ci_high, "ci_high"),
            (s.median, "median"),
            (s.q1, "q1"),
            (s.q3, "q3"),
            (s.min, "min"),
            (s.max, "max"),
        ] {
            close(got, &e[key], &format!("describe {name} {key}"));
        }
    }
}

#[test]
fn t_tests() {
    let r = reference();
    let (a, b, pre, post) = (data(&r, "a"), data(&r, "b"), data(&r, "pre"), data(&r, "post"));
    for (key, alternative) in ALTERNATIVES {
        let settings = TTest { alternative, ..TTest::default() };
        check_t(&one_sample(&a, 4.0, settings).unwrap(), &r["one_sample"][key], &format!("one-sample {key}"));
        check_t(&two_sample(&a, &b, true, settings).unwrap(), &r["student"][key], &format!("Student {key}"));
        check_t(&two_sample(&a, &b, false, settings).unwrap(), &r["welch"][key], &format!("Welch {key}"));
        check_t(&paired(&post, &pre, settings).unwrap(), &r["paired"][key], &format!("paired {key}"));
    }
}

#[test]
fn anova_and_rank_tests() {
    let r = reference();
    let (a, b, c, pre, post) = (data(&r, "a"), data(&r, "b"), data(&r, "c"), data(&r, "pre"), data(&r, "post"));
    let anova = one_way(&[&a, &b, &c]).unwrap();
    close(anova.statistic, &r["anova"]["statistic"], "ANOVA F");
    close(anova.p_value, &r["anova"]["p_value"], "ANOVA p");
    let kruskal = kruskal_wallis(&[&a, &b, &c]).unwrap();
    close(kruskal.statistic, &r["kruskal"]["statistic"], "Kruskal–Wallis H");
    close(kruskal.p_value, &r["kruskal"]["p_value"], "Kruskal–Wallis p");
    for (key, alternative) in ALTERNATIVES {
        let mw = mann_whitney(&a, &b, alternative).unwrap();
        close(mw.statistic, &r["mann_whitney"][key]["statistic"], &format!("Mann–Whitney {key} U"));
        close(mw.p_value, &r["mann_whitney"][key]["p_value"], &format!("Mann–Whitney {key} p"));
        let w = wilcoxon(&post, &pre, alternative).unwrap();
        close(w.statistic, &r["wilcoxon"][key]["statistic"], &format!("Wilcoxon {key} W"));
        close(w.p_value, &r["wilcoxon"][key]["p_value"], &format!("Wilcoxon {key} p"));
    }
}

#[test]
fn corrections_as_statsmodels() {
    let r = reference();
    let p: Vec<f64> = r["corrections"]["p"].as_array().unwrap().iter().map(|v| v.as_f64().unwrap()).collect();
    for (key, correction) in [
        ("bonferroni", Correction::Bonferroni),
        ("holm", Correction::Holm),
        ("sidak", Correction::Sidak),
        ("fdr_bh", Correction::BenjaminiHochberg),
    ] {
        for (i, got) in adjust(&p, correction).into_iter().enumerate() {
            close(got, &r["corrections"][key][i], &format!("{key} [{i}]"));
        }
    }
}

#[test]
fn correlation_and_regression() {
    let r = reference();
    let (x, y) = (data(&r, "x"), data(&r, "y"));
    let p = pearson(&x, &y, Alternative::TwoSided, 0.95).unwrap();
    close(p.statistic, &r["pearson"]["statistic"], "Pearson r");
    close(p.p_value, &r["pearson"]["p_value"], "Pearson p");
    let (lo, hi) = p.ci.unwrap();
    close(lo, &r["pearson"]["ci_low"], "Pearson ci low");
    close(hi, &r["pearson"]["ci_high"], "Pearson ci high");
    let s = spearman(&x, &y, Alternative::TwoSided).unwrap();
    close(s.statistic, &r["spearman"]["statistic"], "Spearman ρ");
    close(s.p_value, &r["spearman"]["p_value"], "Spearman p");
    let l = linear_regression(&x, &y).unwrap();
    for (got, key) in [
        (l.slope, "slope"),
        (l.intercept, "intercept"),
        (l.r, "r"),
        (l.p_value, "p_value"),
        (l.slope_se, "slope_se"),
        (l.intercept_se, "intercept_se"),
    ] {
        close(got, &r["linregress"][key], &format!("regression {key}"));
    }
}
