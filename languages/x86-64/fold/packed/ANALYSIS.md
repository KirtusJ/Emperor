# Measured times and paired comparisons

[Study](MEASUREMENT.md) · [Raw run](timings.csv) · [Analysis program](analyze.py)

Median elapsed nanoseconds per input byte. Whole means one call per buffer. Each cell has 16 observations. The bulk path has a different interface and runs separately.

| Width | Input | P32 | P64 | rust32 | rust64 | unscaled | ER01 | matrix | branch | Bulk |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 1 | emoji | 12.339 | 12.332 | 4.081 | 3.498 | 4.787 | 7.652 | 4.279 | 6.331 | — |
| 1 | layout | 12.174 | 12.215 | 3.983 | 3.512 | 4.731 | 7.499 | 4.253 | 6.117 | — |
| 1 | ascii | 12.188 | 12.163 | 3.971 | 3.488 | 4.728 | 7.467 | 4.238 | 6.222 | — |
| 1 | random | 12.155 | 12.183 | 3.996 | 3.503 | 4.726 | 7.481 | 4.219 | 7.709 | — |
| 1 | late | 12.203 | 12.151 | 3.976 | 3.494 | 4.755 | 7.507 | 4.244 | 5.197 | — |
| 32 | emoji | 1.188 | 1.334 | 1.112 | 0.966 | 1.366 | 3.301 | 2.117 | 3.208 | — |
| 32 | layout | 1.151 | 1.272 | 1.110 | 0.958 | 1.356 | 3.282 | 2.051 | 3.069 | — |
| 32 | ascii | 1.168 | 1.275 | 1.112 | 0.978 | 1.372 | 3.263 | 2.058 | 3.177 | — |
| 32 | random | 1.169 | 1.289 | 1.114 | 0.974 | 1.370 | 3.256 | 2.060 | 4.919 | — |
| 32 | late | 1.169 | 1.275 | 1.115 | 0.974 | 1.373 | 3.291 | 2.059 | 2.820 | — |
| 4096 | emoji | 0.949 | 0.783 | 1.016 | 0.890 | 1.258 | 2.997 | 2.016 | 2.897 | — |
| 4096 | layout | 0.915 | 0.773 | 1.008 | 0.886 | 1.278 | 2.945 | 2.021 | 2.787 | — |
| 4096 | ascii | 0.924 | 0.780 | 1.032 | 0.901 | 1.278 | 2.949 | 2.016 | 2.826 | — |
| 4096 | random | 0.926 | 0.779 | 1.024 | 0.898 | 1.265 | 2.951 | 2.068 | 4.649 | — |
| 4096 | late | 0.926 | 0.779 | 1.029 | 0.899 | 1.265 | 2.938 | 2.018 | 2.480 | — |
| whole | emoji | 0.934 | 0.789 | 1.053 | 0.908 | 1.297 | 3.057 | 2.080 | 3.025 | 0.494 |
| whole | layout | 0.911 | 0.758 | 1.004 | 0.887 | 1.248 | 2.940 | 2.019 | 2.782 | 0.545 |
| whole | ascii | 0.920 | 0.774 | 1.019 | 0.895 | 1.263 | 2.929 | 2.018 | 2.840 | 0.387 |
| whole | random | 0.920 | 0.773 | 1.025 | 0.901 | 1.264 | 2.942 | 2.019 | 4.659 | 8.918 |
| whole | late | 0.918 | 0.776 | 1.028 | 0.897 | 1.263 | 2.947 | 2.025 | 2.485 | 1.631 |

## Paired time ratios

Each cell gives the median of the per-round ratios and the number of strict wins for the numerator out of 16. A smaller ratio favors the numerator. The first two columns on whole inputs are the primary comparisons.

| Width | Input | P32 / rust32 | P64 / rust64 | P32 / ER01 | P64 / ER01 | P32 / matrix | P64 / matrix | rust64 / unscaled |
|---|---|---:|---:|---:|---:|---:|---:|---:|
| 1 | emoji | 3.014 (0) | 3.501 (0) | 1.616 (0) | 1.617 (0) | 2.863 (0) | 2.857 (0) | 0.734 (15) |
| 1 | layout | 3.064 (0) | 3.473 (0) | 1.624 (0) | 1.626 (0) | 2.866 (0) | 2.879 (0) | 0.740 (16) |
| 1 | ascii | 3.057 (0) | 3.484 (0) | 1.628 (0) | 1.632 (0) | 2.865 (0) | 2.870 (0) | 0.738 (16) |
| 1 | random | 3.040 (0) | 3.494 (0) | 1.628 (0) | 1.627 (0) | 2.883 (0) | 2.886 (0) | 0.741 (16) |
| 1 | late | 3.067 (0) | 3.478 (0) | 1.630 (0) | 1.626 (0) | 2.873 (0) | 2.868 (0) | 0.738 (16) |
| 32 | emoji | 1.052 (1) | 1.344 (1) | 0.358 (16) | 0.403 (16) | 0.566 (16) | 0.639 (16) | 0.709 (15) |
| 32 | layout | 1.040 (3) | 1.322 (0) | 0.352 (16) | 0.388 (16) | 0.561 (16) | 0.620 (16) | 0.709 (16) |
| 32 | ascii | 1.052 (3) | 1.302 (0) | 0.359 (16) | 0.390 (16) | 0.567 (16) | 0.619 (16) | 0.711 (16) |
| 32 | random | 1.046 (4) | 1.321 (0) | 0.359 (16) | 0.396 (16) | 0.566 (16) | 0.625 (16) | 0.710 (16) |
| 32 | late | 1.048 (3) | 1.309 (0) | 0.355 (16) | 0.387 (16) | 0.568 (16) | 0.619 (16) | 0.708 (16) |
| 4096 | emoji | 0.928 (15) | 0.868 (16) | 0.311 (15) | 0.262 (16) | 0.464 (15) | 0.384 (16) | 0.706 (16) |
| 4096 | layout | 0.901 (16) | 0.865 (16) | 0.312 (16) | 0.261 (16) | 0.450 (16) | 0.378 (16) | 0.699 (16) |
| 4096 | ascii | 0.894 (16) | 0.864 (16) | 0.314 (16) | 0.264 (16) | 0.458 (16) | 0.386 (16) | 0.710 (16) |
| 4096 | random | 0.902 (16) | 0.866 (16) | 0.314 (16) | 0.263 (16) | 0.448 (16) | 0.381 (16) | 0.710 (16) |
| 4096 | late | 0.903 (16) | 0.869 (16) | 0.316 (16) | 0.265 (16) | 0.459 (16) | 0.385 (16) | 0.710 (16) |
| whole | emoji | 0.895 (14) | 0.859 (15) | 0.312 (16) | 0.258 (16) | 0.454 (15) | 0.382 (16) | 0.704 (16) |
| whole | layout | 0.911 (16) | 0.857 (16) | 0.309 (16) | 0.259 (16) | 0.448 (16) | 0.377 (16) | 0.706 (16) |
| whole | ascii | 0.903 (16) | 0.866 (16) | 0.313 (16) | 0.264 (16) | 0.455 (16) | 0.383 (16) | 0.707 (16) |
| whole | random | 0.900 (15) | 0.860 (16) | 0.313 (16) | 0.263 (16) | 0.455 (16) | 0.382 (16) | 0.710 (16) |
| whole | late | 0.896 (16) | 0.861 (16) | 0.314 (16) | 0.264 (16) | 0.454 (16) | 0.383 (16) | 0.710 (16) |

* P32 against rust32 won 77 of 80 whole-buffer pairs. 5 of 5 inputs met both thresholds.
* P64 against rust64 won 79 of 80 whole-buffer pairs. 5 of 5 inputs met both thresholds.
* P32 against ER01 won 80 of 80 whole-buffer pairs. 5 of 5 inputs met both thresholds.
* P64 against ER01 won 80 of 80 whole-buffer pairs. 5 of 5 inputs met both thresholds.
* P32 against matrix won 79 of 80 whole-buffer pairs. 5 of 5 inputs met both thresholds.
* P64 against matrix won 80 of 80 whole-buffer pairs. 5 of 5 inputs met both thresholds.
* rust64 against unscaled won 80 of 80 whole-buffer pairs. 5 of 5 inputs met both thresholds.

## Setup

Median nanoseconds per operation across 16 batches. Binding includes validation and policy agreement. It is timed independently of the other two operations.

| Operation | ns per operation |
|---|---:|
| generate32 | 3066.15 |
| type32 | 109.96 |
| binding32 | 30617.71 |
| generate64 | 3147.40 |
| type64 | 632.23 |
| binding64 | 30802.08 |
