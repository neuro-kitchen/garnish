"""garnish: Statistics, linear algebra, clustering and figures for scientific results.

Modules mirror the Rust crates: ``garnish.ops`` provides statistics, GPU/CPU linear algebra
(PCA) and clustering (K-Means, HDBSCAN), and ``garnish.plot`` draws figures in ggplot's grammar.
``@garnish.op`` and its companions (``garnish.script``) declare script ops discovered in ``.garnish/ops/``.
"""

from __future__ import annotations

import sys
from typing import Any

from garnish import _native
from garnish._native import __version__

for _name in ("ops",):
    if hasattr(_native, _name):
        _module = getattr(_native, _name)
        sys.modules[f"{__name__}.{_name}"] = _module
        globals()[_name] = _module

from garnish import plot  # noqa: E402
from garnish.script import Figure, Table, input, op, output, param, port  # noqa: E402


def run(op_id: str, table: str, **params: Any) -> dict[str, Any]:
    """Run built-in op ``op_id`` (``"welch_anova"``) on the table file ``table``, as the app, the
    command line and a pipeline run it. Parameters are the op's (``value="rate", by="condition"``);
    ``garnish ops <op>`` lists them. A result table comes back as a dict of columns; a figure as
    ``{"svg": ..., "spec": ...}``.
    """
    text = {k: ("true" if v is True else "false" if v is False else str(v)) for k, v in params.items()}
    return _native.ops.run(op_id, str(table), text)


__all__ = ["Figure", "Table", "__version__", "input", "op", "ops", "output", "param", "plot", "port", "run"]
