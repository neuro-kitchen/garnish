import json

import numpy as np
import pytest
from scipy import stats

import garnish

rng = np.random.default_rng(7)
A = np.round(rng.normal(5, 2, 13), 1)
B = np.round(rng.normal(6, 2.5, 11), 1)
C = np.round(rng.normal(7, 2, 9), 1)


@pytest.mark.parametrize("alternative", ["two-sided", "less", "greater"])
def test_t_tests_match_scipy(alternative):
    for equal_var in (False, True):
        ours = garnish.ops.ttest_ind(A, B, equal_var=equal_var, alternative=alternative)
        theirs = stats.ttest_ind(A, B, equal_var=equal_var, alternative=alternative)
        assert ours["statistic"] == pytest.approx(theirs.statistic, rel=1e-9)
        assert ours["p_value"] == pytest.approx(theirs.pvalue, rel=1e-9)


def test_anova_and_rank_tests_match_scipy():
    assert garnish.ops.anova([A, B, C])["p_value"] == pytest.approx(stats.f_oneway(A, B, C).pvalue, rel=1e-9)
    assert garnish.ops.kruskal([A, B, C])["p_value"] == pytest.approx(stats.kruskal(A, B, C).pvalue, rel=1e-9)
    mw = stats.mannwhitneyu(A, B, method="asymptotic")
    assert garnish.ops.mannwhitneyu(A, B)["p_value"] == pytest.approx(mw.pvalue, rel=1e-9)


def test_describe_and_regression():
    d = garnish.ops.describe(np.append(A, np.nan))
    assert d["n"] == len(A) and d["missing"] == 1
    assert d["sd"] == pytest.approx(A.std(ddof=1), rel=1e-12)
    line = garnish.ops.linregress(A[:9], C)
    assert line["slope"] == pytest.approx(stats.linregress(A[:9], C).slope, rel=1e-9)


def test_pipeline_order_and_errors():
    spec = {"schema_version": 1, "nodes": [
        {"id": "b", "op": "pairwise", "inputs": ["a"]},
        {"id": "a", "op": "describe", "inputs": ["input"]},
    ]}
    assert garnish.pipeline.order(json.dumps(spec)) == ["a", "b"]
    spec["nodes"][1]["inputs"] = ["b"]
    with pytest.raises(ValueError, match="cycle"):
        garnish.pipeline.order(json.dumps(spec))
