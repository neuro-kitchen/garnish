"""Writes reference.json: garnish-ops' statistics computed by SciPy and statsmodels on fixed data,
for `tests/it/reference.rs` to compare against. Run it again after changing the data:

    uv run --with scipy --with statsmodels python crates/garnish-ops/tests/fixtures/make_reference.py
"""

import json
import pathlib

import numpy as np
from scipy import stats
from statsmodels.stats.multitest import multipletests

rng = np.random.default_rng(20261123)
# Rounded to one decimal, so the rank tests meet ties
a = np.round(rng.normal(5.0, 2.0, 13), 1)
b = np.round(rng.normal(6.2, 2.6, 11), 1)
c = np.round(rng.normal(7.0, 1.8, 9), 1)
pre = np.round(rng.normal(10.0, 2.0, 15), 1)
post = np.round(pre + rng.normal(0.8, 1.2, 15), 1)
x = np.round(rng.normal(0.0, 1.0, 20), 2)
y = np.round(0.6 * x + rng.normal(0.0, 1.0, 20), 2)
ALTERNATIVES = ["two-sided", "less", "greater"]


def describe(v):
    n = len(v)
    sem = v.std(ddof=1) / np.sqrt(n)
    half = stats.t.ppf(0.975, n - 1) * sem
    q1, med, q3 = np.quantile(v, [0.25, 0.5, 0.75])
    return dict(n=n, mean=v.mean(), sd=v.std(ddof=1), sem=sem, ci_low=v.mean() - half, ci_high=v.mean() + half,
                median=med, q1=q1, q3=q3, min=v.min(), max=v.max())


def ttest(r, estimate):
    ci = r.confidence_interval(0.95)
    return dict(statistic=r.statistic, df=r.df, p_value=r.pvalue, estimate=estimate, ci_low=ci.low, ci_high=ci.high)


reference = {
    "data": {k: v.tolist() for k, v in dict(a=a, b=b, c=c, pre=pre, post=post, x=x, y=y).items()},
    "describe": {"a": describe(a), "b": describe(b)},
    "one_sample": {alt: ttest(stats.ttest_1samp(a, 4.0, alternative=alt), a.mean()) for alt in ALTERNATIVES},
    "student": {alt: ttest(stats.ttest_ind(a, b, alternative=alt), a.mean() - b.mean()) for alt in ALTERNATIVES},
    "welch": {alt: ttest(stats.ttest_ind(a, b, equal_var=False, alternative=alt), a.mean() - b.mean())
              for alt in ALTERNATIVES},
    "paired": {alt: ttest(stats.ttest_rel(post, pre, alternative=alt), (post - pre).mean()) for alt in ALTERNATIVES},
    "anova": dict(zip(["statistic", "p_value"], stats.f_oneway(a, b, c))),
    "mann_whitney": {alt: dict(zip(["statistic", "p_value"], stats.mannwhitneyu(a, b, alternative=alt,
                                                                               method="asymptotic")))
                     for alt in ALTERNATIVES},
    "wilcoxon": {alt: dict(zip(["statistic", "p_value"], stats.wilcoxon(post, pre, alternative=alt,
                                                                        zero_method="wilcox", correction=False,
                                                                        method="approx")))
                 for alt in ALTERNATIVES},
    "kruskal": dict(zip(["statistic", "p_value"], stats.kruskal(a, b, c))),
    "corrections": {"p": [0.01, 0.04, 0.03, 0.005, 0.2, 0.04]},
}
for name in ["bonferroni", "holm", "sidak", "fdr_bh"]:
    reference["corrections"][name] = multipletests(reference["corrections"]["p"], method=name)[1].tolist()
pr = stats.pearsonr(x, y)
ci = pr.confidence_interval(0.95)
reference["pearson"] = dict(statistic=pr.statistic, p_value=pr.pvalue, ci_low=ci.low, ci_high=ci.high)
reference["spearman"] = dict(zip(["statistic", "p_value"], stats.spearmanr(x, y)))
lr = stats.linregress(x, y)
reference["linregress"] = dict(slope=lr.slope, intercept=lr.intercept, r=lr.rvalue, p_value=lr.pvalue,
                               slope_se=lr.stderr, intercept_se=lr.intercept_stderr)


def plain(value):
    """Plain JSON: an infinite bound (a one-sided interval) is written as null, which JSON can carry
    and the Rust test reads as infinite."""
    if isinstance(value, dict):
        return {k: plain(v) for k, v in value.items()}
    if isinstance(value, (list, tuple)):
        return [plain(v) for v in value]
    if isinstance(value, (np.floating, np.integer, float)):
        return float(value) if np.isfinite(value) else None
    return value


path = pathlib.Path(__file__).with_name("reference.json")
path.write_text(json.dumps(plain(reference), indent=1, allow_nan=False) + "\n")
print(f"wrote {path}")
