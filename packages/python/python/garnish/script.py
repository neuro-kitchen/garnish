"""Your Python function as a garnish operation: a pipeline step in the app.

Mark a function of a table with :func:`op` (and :func:`param`, :func:`input`, :func:`output`)::

    import garnish

    @garnish.op(family="Tables")
    @garnish.param("limit", 4.0, min=0.0, unit="cm")
    def keep_big(table: garnish.Table, limit: float = 4.0) -> garnish.Table:
        \"\"\"Keep the rows with long petals.\"\"\"
        ...

The app reads the file (kitchen-scripts): inputs and parameters from the signature, ``name=``,
``family=``, ``description=`` (else the docstring's first line). The decorators do not change the
function: it is called as written. They are the same as in every neuro-kitchen app (kitchen's
``kitchen_pipeline``).
"""

from __future__ import annotations

__all__ = ["Figure", "Table", "input", "op", "output", "param", "port"]


def _meta(fn) -> dict:
    meta = fn.__dict__.get("__kitchen__")
    if meta is None:
        meta = {"op": None, "params": [], "inputs": [], "outputs": []}
        fn.__kitchen__ = meta
    return meta


def port(type_name: str) -> type:
    """A type to annotate with: ``def f(t: garnish.port("table"))``."""
    return type(type_name.capitalize(), (), {"__kitchen_port__": type_name.lower()})


Table = port("table")
Figure = port("figure")


def op(
    fn=None,
    *,
    name=None,
    family=None,
    description=None,
    output=None,
    title=None,
    summary=None,
    **extra,
):
    """Mark ``fn`` as an operation (``@garnish.op`` or ``@garnish.op(...)``).

    ``title`` and ``summary`` are the former names of ``name`` and ``description``.
    """

    def mark(f):
        args = {
            "name": name or title,
            "family": family,
            "description": description or summary,
            "output": output,
        }
        args.update(extra)
        _meta(f)["op"] = {k: v for k, v in args.items() if v is not None}
        return f

    return mark(fn) if callable(fn) else mark


def param(name, default=None, *, min=None, max=None, unit=None, choices=None, hint=None):
    """Declare or refine the parameter ``name``: its default, range, unit, choices, a hint."""

    def mark(f):
        d = {
            "name": name,
            "default": default,
            "min": min,
            "max": max,
            "unit": unit,
            "choices": list(choices) if choices else None,
            "hint": hint,
        }
        _meta(f)["params"].insert(0, {k: v for k, v in d.items() if v is not None})
        return f

    return mark


def input(name, type, *, optional=False):
    """Declare the input ``name`` of type ``type`` (``"table"``)."""

    def mark(f):
        _meta(f)["inputs"].insert(0, {"name": name, "type": str(type), "optional": bool(optional)})
        return f

    return mark


def output(name, type):
    """Declare the output ``name`` of type ``type``; with several, the function returns a dict."""

    def mark(f):
        _meta(f)["outputs"].insert(0, {"name": name, "type": str(type)})
        return f

    return mark
