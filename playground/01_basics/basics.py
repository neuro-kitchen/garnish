"""01 basics: describe, test and plot the example table (rates.csv)."""

import pathlib

import garnish
from garnish.plot import aes, geom_bar, geom_errorbar, geom_point, ggplot, jitter, labs

here = pathlib.Path(__file__).parent
table = here / "rates.csv"

baseline = [4.1, 5.0, 3.8, 5.2, 4.6, 5.9]
stimulus = [6.2, 7.4, 5.9, 9.1, 8.3, 10.2]
print("baseline:", garnish.ops.describe(baseline))
print("paired t-test:", garnish.ops.ttest_rel(stimulus, baseline))

fig = (ggplot(aes(x="condition", y="rate", color="genotype"))
       + geom_bar() + geom_errorbar() + geom_point(position=jitter(0.15), alpha=0.7)
       + labs(title="Firing rate by condition"))
out = here.parent / "output"
out.mkdir(exist_ok=True)
fig.save(table, out / "rates.svg")
fig.save(table, out / "rates.pdf")
print("figures in", out)
