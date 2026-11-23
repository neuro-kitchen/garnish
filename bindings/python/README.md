# garnish (Python)

Statistics and figures for scientific results, from Arrow and Polars tables, from Python.

```python
import numpy as np
import garnish
y = garnish.ops.scale(np.arange(8.0), factor=0.5, offset=-1.0)
```

Development: `uv run --project ../.. maturin develop --profile validate` here, then
`uv run pytest bindings/python/tests` at the repository root.
