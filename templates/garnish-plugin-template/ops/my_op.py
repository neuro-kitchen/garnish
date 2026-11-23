"""my_op: an operation written in Python, run by garnish on blocks of the data."""

import numpy as np


def my_op(block: np.ndarray, *, gain: float = 1.0) -> np.ndarray:
    """Every parameter has its default in the signature: the app shows them."""
    return block * gain
