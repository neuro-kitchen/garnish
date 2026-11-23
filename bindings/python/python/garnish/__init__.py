"""garnish: Statistics and figures for scientific results, from Arrow and Polars tables.
Modules mirror the Rust crates: ``garnish.ops`` runs operations, ``garnish.pipeline`` checks pipelines
described as data (JSON / TOML), ``garnish.plot`` is the domain.
"""

import sys

from garnish import _native
from garnish._native import __version__

# The extension's submodules, importable as `garnish.runtime` and `from garnish.ops import scale`
for _name in ("runtime", "ops", "pipeline", "plot"):
    if hasattr(_native, _name):
        _module = getattr(_native, _name)
        sys.modules[f"{__name__}.{_name}"] = _module
        globals()[_name] = _module

__all__ = ["__version__", "ops", "pipeline"]
