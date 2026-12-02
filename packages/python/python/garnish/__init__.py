"""garnish: Statistics, linear algebra, clustering and figures for scientific results.

Modules mirror the Rust crates: ``garnish.ops`` provides statistics, GPU/CPU linear algebra
(PCA) and clustering (K-Means, HDBSCAN), and ``garnish.plot`` draws figures in ggplot's grammar.
``@garnish.op`` and ``@garnish.param`` declare script ops discovered in ``.garnish/ops/``.
"""

from __future__ import annotations

import sys
from typing import Any, Callable

from garnish import _native
from garnish._native import __version__

for _name in ("ops",):
    if hasattr(_native, _name):
        _module = getattr(_native, _name)
        sys.modules[f"{__name__}.{_name}"] = _module
        globals()[_name] = _module

from garnish import plot  # noqa: E402


def op(
    *,
    family: str = "Scripts",
    title: str | None = None,
    summary: str | None = None,
) -> Callable[[Callable[..., Any]], Callable[..., Any]]:
    """Mark a Python function in ``.garnish/ops/`` as a garnish script op."""

    def decorator(fn: Callable[..., Any]) -> Callable[..., Any]:
        fn._garnish_op = {
            "family": family,
            "title": title or fn.__name__.replace("_", " ").title(),
            "summary": summary or (fn.__doc__ or "").strip().splitlines()[0] if fn.__doc__ else "",
        }
        return fn

    return decorator


def param(
    name: str,
    default: Any,
    *,
    min: float | None = None,
    max: float | None = None,
    unit: str | None = None,
    hint: str = "",
) -> Callable[[Callable[..., Any]], Callable[..., Any]]:
    """Attach a parameter specification to a ``@garnish.op`` function."""

    def decorator(fn: Callable[..., Any]) -> Callable[..., Any]:
        params = getattr(fn, "_garnish_params", [])
        params.append({"name": name, "default": default, "min": min, "max": max, "unit": unit, "hint": hint})
        fn._garnish_params = params
        return fn

    return decorator


def run(op_id: str, table: str, **params: Any) -> dict[str, Any]:
    """Run built-in op ``op_id`` (``"welch_anova"``) on the table file ``table``, as the app, the
    command line and a pipeline run it. Parameters are the op's (``value="rate", by="condition"``);
    ``garnish ops <op>`` lists them. A result table comes back as a dict of columns; a figure as
    ``{"svg": ..., "spec": ...}``.
    """
    text = {k: ("true" if v is True else "false" if v is False else str(v)) for k, v in params.items()}
    return _native.ops.run(op_id, str(table), text)


__all__ = ["__version__", "op", "ops", "param", "plot", "run"]
