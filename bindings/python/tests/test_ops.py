import json

import numpy as np
import pytest

import garnish


def test_scale_matches_numpy():
    x = np.random.default_rng(0).standard_normal((3, 1001))
    y = garnish.ops.scale(x, factor=0.5, offset=-3.0)
    assert y.shape == x.shape
    np.testing.assert_allclose(y, x * 0.5 - 3.0, rtol=1e-12)


def test_pipeline_order_and_errors():
    spec = {"schema_version": 1, "nodes": [
        {"id": "b", "op": "scale", "inputs": ["a"]},
        {"id": "a", "op": "scale", "inputs": ["input"]},
    ]}
    assert garnish.pipeline.order(json.dumps(spec)) == ["a", "b"]
    spec["nodes"][1]["inputs"] = ["b"]
    with pytest.raises(ValueError, match="cycle"):
        garnish.pipeline.order(json.dumps(spec))
