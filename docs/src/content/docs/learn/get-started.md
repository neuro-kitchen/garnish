---
title: Get started
description: Build garnish from source and run a first test and figure.
---

garnish is not released yet: build it from a clone, beside a checkout of
[lienzo](https://github.com/neuro-kitchen/lienzo) (its figures).

```bash
git clone https://github.com/neuro-kitchen/lienzo
git clone https://github.com/neuro-kitchen/garnish && cd garnish
uv sync                                  # Python: garnish (editable, built by maturin) and lienzo
cargo install --path apps/cli            # the garnish command
```

With the example table, `playground/01_basics/rates.csv`:

```bash
cd playground/01_basics
garnish describe rates.csv --value rate --by condition
garnish test rates.csv --value rate --by condition --test pairwise --correction holm
garnish plot figure.json rates.csv -o rates.pdf
garnish ops                              # every op; `garnish run <op> rates.csv key=value …` runs one
```

```python
import garnish
from garnish.plot import ggplot, aes, geom_bar, geom_errorbar

garnish.ops.ttest_ind([4.1, 5.0, 3.8], [6.2, 5.9, 7.1])           # Welch's, as SciPy's
(ggplot(aes(x="condition", y="rate")) + geom_bar() + geom_errorbar()).save("rates.csv", "rates.pdf")
```

The whole example is `playground/01_basics/basics.py` (`uv run python playground/01_basics/basics.py`).
