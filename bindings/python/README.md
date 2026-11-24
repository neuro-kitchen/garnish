# garnish (Python)

Statistics and figures for scientific results, from Arrow and Polars tables, from Python.

```python
import garnish
from garnish.plot import ggplot, aes, geom_boxplot, geom_point, jitter

garnish.ops.describe([4.1, 5.0, 3.8, 6.2])                      # n, mean, sd, sem, ci, quartiles
garnish.ops.ttest_ind([4.1, 5.0, 3.8], [6.2, 5.9, 7.1])          # Welch's, as scipy.stats.ttest_ind
garnish.ops.multipletests([0.01, 0.04, 0.03], method="holm")

fig = ggplot(aes(x="condition", y="rate")) + geom_boxplot() + geom_point(position=jitter(0.2))
fig.save("rates.csv", "rates.svg")
fig.data("rates.csv")                                            # shows itself in Jupyter / marimo
```

Development: `uv run --project ../.. maturin develop --profile validate` here, then
`uv run pytest bindings/python/tests` at the repository root.
