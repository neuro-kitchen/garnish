---
title: Get started
description: Install garnish, run a first operation.
---
```bash
pip install garnish
garnish describe rates.csv --value rate --by condition
garnish plot figure.json rates.csv -o rates.pdf
```

```python
import garnish
from garnish.plot import ggplot, aes, geom_bar, geom_errorbar

garnish.ops.ttest_ind([4.1, 5.0, 3.8], [6.2, 5.9, 7.1])
(ggplot(aes(x="condition", y="rate")) + geom_bar() + geom_errorbar()).save("rates.csv", "rates.pdf")
```
