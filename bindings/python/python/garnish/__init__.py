"""garnish: Statistics and figures for scientific results, from Arrow and Polars tables.

Modules mirror the Rust crates: ``garnish.ops`` is the statistics (descriptive statistics, t-tests,
ANOVA, rank tests, corrections, correlation, regression; SciPy's names and results),
``garnish.pipeline`` checks analyses described as data (JSON / TOML), ``garnish.plot`` draws
figures in ggplot's grammar.
"""

import sys

from garnish import _native
from garnish._native import __version__

# The extension's submodules, importable as `garnish.ops` and `from garnish.ops import ttest_ind`
for _name in ("ops", "pipeline"):
    if hasattr(_native, _name):
        _module = getattr(_native, _name)
        sys.modules[f"{__name__}.{_name}"] = _module
        globals()[_name] = _module

from garnish import plot  # noqa: E402  (the Python layer over `_native.plot`)

__all__ = ["__version__", "ops", "pipeline", "plot"]
