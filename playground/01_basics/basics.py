"""01 basics: run an operation, compare it with NumPy."""

import numpy as np

import garnish

x = np.random.default_rng(0).standard_normal((32, 100_000))
y = garnish.ops.scale(x, factor=0.5, offset=-3.0)
error = np.abs(y - (x * 0.5 - 3.0)).max()
print(f"scale of {x.size:,} values, max error {error:.2e}")
