---
title: Get started
description: Install garnish, run a first operation.
---
```bash
pip install garnish
garnish doctor           # what this build can do: formats, operations
```

```python
import numpy as np
import garnish

y = garnish.ops.scale(np.arange(8.0), factor=0.5, offset=-1.0)
```
