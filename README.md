# flux-census

A population is a list of individuals with one numeric metric each; this
crate computes the descriptive statistics of that metric — mean, median,
population standard deviation, percentiles, z-score outliers, and an
endpoint trend of recorded aggregates.

```toml
[dependencies]
flux-census = "0.1.1"
```

## Why it exists

What summary of a fleet's current metric values can be computed exactly,
in one pass over a stored list, with no sampling and no inference? That
is the whole question. The negative space: this is not a statistics
library in the inferential sense. There are no confidence intervals, no
hypothesis tests, no streaming/online algorithms, no weighted statistics,
and no regression. If you need those, use a general statistics crate
(e.g. `statistical` or `ndarray-stats`) or
[lau-probability-theory](https://github.com/SuperInstance/lau-probability-theory)
for distributions and tests. `flux-census` exists so a FLUX agent can ask
"where does this individual sit in the current population?" with a
zero-dependency type whose conventions are stated below.

## Theory

Let the metrics be $x_1,\dots,x_n$ (the `metric: f64` field of each
`Individual`; `id: u16`, `group: u8`, and `timestamp: i64` are labels and
do not enter the arithmetic).

- **Mean** $\bar x = \frac1n\sum x_i$.
- **Population variance** $\sigma^2 = \frac1n\sum (x_i-\bar x)^2$ —
  divided by $n$, not $n-1$. This is the variance *of this population*,
  not an unbiased estimate of a larger population's variance. For a
  sample-variance convention you must rescale by $n/(n-1)$ yourself.
- **Median**: middle value of the sorted metrics, or the mean of the two
  middle values for even $n$.
- **Percentile** `percentile(p)`: nearest-rank by truncation,
  `sorted[floor(p·(n−1))]`, clamped to the last index. There is **no
  interpolation** between order statistics, and $p$ outside $\[0,1]$ is
  not rejected: $p<0$ truncates toward zero in the cast and behaves like
  a small index, $p>1$ clamps to the maximum.
- **Outliers** `outliers(t)`: individuals with
  $|x_i-\bar x| > t\sigma$. With $t$ as a z-score threshold. Note the
  masking effect: the outliers themselves inflate $\sigma$, so a single
  extreme value in a small population may not exceed any threshold
  (for $n$ points, no z-score can exceed $\sqrt{n-1}$).
- **Trend** `trend()`: $(last-first)/|first|$ over aggregates recorded
  with `record_aggregate`. Endpoints only — intermediate values, spacing,
  and timestamps are ignored. It is a relative change, not a slope.

Empty-population convention: `stats()` returns all zeros with
`count = 0`; `percentile` returns `0.0`; `trend` returns `0.0` with
fewer than two aggregates or a zero first aggregate. Zero is a sentinel
here, not a measurement — check `count`.

Sorting uses `f64::total_cmp`, so NaN metrics sort deterministically
(above $+\infty$) instead of panicking; a NaN metric still poisons the
mean and standard deviation to NaN. Duplicate `id`s are allowed:
`remove(id)` removes *all* individuals with that id, `update` and `find`
act on the first.

## Worked example

Metrics $2,4,4,4,5,5,7,9$: mean $5$, population variance
$(9+1+1+1+0+0+4+16)/8 = 4$, so $\sigma = 2$ exactly; median $4.5$.

```rust
use flux_census::Census;

let mut c = Census::new();
for (i, m) in [2.0, 4.0, 4.0, 4.0, 5.0, 5.0, 7.0, 9.0].iter().enumerate() {
    c.add(i as u16, 0, *m, 0);
}
let s = c.stats();
assert_eq!((s.count, s.mean, s.median, s.stddev, s.min, s.max),
           (8, 5.0, 4.5, 2.0, 2.0, 9.0));
assert_eq!(c.percentile(0.5), 4.0); // floor(0.5*7)=3rd index, no interpolation
assert_eq!(c.top_n(1)[0].metric, 9.0);
c.record_aggregate(100.0);
c.record_aggregate(110.0);
assert!((c.trend() - 0.1).abs() < 1e-12);
```

## API guide

| Operation | Signature | Cost | Failure mode |
|---|---|---|---|
| add | `add(&mut self, id: u16, group: u8, metric: f64, ts: i64)` | O(1) amortised | none; duplicates allowed |
| remove / update / find | `remove(id) -> bool`, `update(id, metric) -> bool`, `find(id) -> Option<&Individual>` | O(n) | `false`/`None` if id absent |
| stats | `stats() -> Stats`, `group_stats(group: u8) -> Stats` | O(n log n) (sort for median) | zero sentinel when empty |
| ranking | `top_n(n)`, `bottom_n(n) -> Vec<&Individual>` | O(n log n) | returns fewer if $n$ exceeds population |
| percentile | `percentile(p: f64) -> f64` | O(n log n) | `0.0` when empty |
| trend | `record_aggregate(v)`, `trend() -> f64` | O(1) | `0.0` sentinel, see Theory |
| outliers | `outliers(threshold: f64) -> Vec<&Individual>` | O(n log n) | empty if $n<2$ |

`Stats { mean, median, stddev, min, max, count }` and
`Individual { id, group, metric, timestamp }` are plain public-field
structs. No operation panics on caller input; there is no error type.

## Honest limitations

- Everything is recomputed from the stored `Vec` on each query; there is
  no incremental update. Fine for fleet-sized populations, wrong tool
  for millions of points queried repeatedly.
- Population (÷n) variance only; no sample variance, skewness, kurtosis,
  covariance, or correlation.
- `id` is `u16` (65 536 distinct ids) and `group` is `u8`; both are
  labels, uniqueness is not enforced.
- Timestamps are stored and never used.
- NaN/infinite metrics are accepted and propagate into mean/stddev.

## Not this? Look next

- Need inference (tests, intervals, distributions)? Use
  [lau-probability-theory](https://github.com/SuperInstance/lau-probability-theory)
  — this crate only describes the population in hand.
- Need entropy of the metric distribution? Use
  [lau-information-theory](https://github.com/SuperInstance/lau-information-theory)
  (`shannon_entropy` over a histogram you build); census has no binning.
- Need per-agent trust scores rather than population summaries? That is
  [flux-trust](https://github.com/SuperInstance/flux-trust).

## Goes with

Recipe: agents report a metric → `Census::add(id, group, metric, ts)` →
`group_stats` per cohort → `outliers(2.5)` flags individuals for
[flux-trust](https://github.com/SuperInstance/flux-trust) observation or
[plato-deadband](https://github.com/SuperInstance/plato-deadband) P0
review. Handoff types are plain: `f64` metrics in, `Stats` /
`Vec<&Individual>` out. Periodic `record_aggregate(stats().mean)` feeds
`trend()`.

## Help improve / expand

- Add a checked sample-variance accessor `sample_stddev() -> Option<f64>`
  (None for $n<2$); done when a test pins
  `sample = population * sqrt(n/(n-1))` on the worked example.
- Interpolated percentile (linear, type-7) as a *separate* method; the
  existing truncation convention must not change silently.
- A population where `stats()` disagrees with hand computation falsifies
  the Theory section — submit the metric list.

## References

- Press, W. H. et al. (2007). *Numerical Recipes*, 3rd ed., §14.1
  (descriptive statistics; population vs sample variance).
- Hyndman, R. J. & Fan, Y. (1996). Sample quantiles in statistical
  packages. *The American Statistician* 50(4), 361–365. (This crate's
  percentile is a truncated nearest-rank rule, none of their nine types
  exactly — stated so nobody assumes type 7.)

MIT. Zero dependencies.
