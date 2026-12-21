# Four-step loop and host-specific controls

[Design](../GROUPS.md) · [Raw timings](timings.csv) · [Analysis](results.py)

Each time is the median ns per byte from 16 rounds. Each ratio is the median of 16 paired time ratios with the four-step loop in the numerator. Parentheses show strict wins. A smaller ratio favors GB01.

| Width | Input | Rust 64 | P64 | GB01 | ER01 | vs Rust 64 | vs P64 | vs ER01 |
|---|---|---:|---:|---:|---:|---:|---:|---:|
| whole | emoji | 0.452 | 0.766 | 0.489 | 2.932 | 1.083 (3) | 0.638 (16) | 0.167 (16) |
| whole | layout | 0.451 | 0.781 | 0.492 | 3.013 | 1.091 (0) | 0.632 (16) | 0.166 (16) |
| whole | ascii | 0.462 | 0.772 | 0.495 | 2.926 | 1.072 (0) | 0.641 (16) | 0.169 (16) |
| whole | random | 0.461 | 0.773 | 0.495 | 2.936 | 1.085 (1) | 0.642 (16) | 0.169 (16) |
| whole | late | 0.461 | 0.774 | 0.498 | 2.948 | 1.082 (1) | 0.642 (16) | 0.168 (16) |
| 4096 | emoji | 0.455 | 0.772 | 0.495 | 2.939 | 1.086 (2) | 0.641 (16) | 0.168 (16) |
| 4096 | layout | 0.447 | 0.763 | 0.486 | 2.951 | 1.083 (0) | 0.636 (16) | 0.165 (16) |
| 4096 | ascii | 0.463 | 0.775 | 0.498 | 2.931 | 1.076 (0) | 0.642 (16) | 0.170 (16) |
| 4096 | random | 0.462 | 0.779 | 0.498 | 2.949 | 1.078 (0) | 0.639 (16) | 0.169 (16) |
| 4096 | late | 0.462 | 0.777 | 0.499 | 2.934 | 1.079 (0) | 0.642 (16) | 0.170 (16) |
| 32 | emoji | 0.491 | 1.288 | 0.766 | 3.045 | 1.559 (0) | 0.594 (16) | 0.250 (16) |
| 32 | layout | 0.484 | 1.291 | 0.759 | 3.048 | 1.564 (0) | 0.591 (16) | 0.249 (16) |
| 32 | ascii | 0.499 | 1.293 | 0.760 | 3.081 | 1.522 (0) | 0.587 (16) | 0.247 (16) |
| 32 | random | 0.498 | 1.304 | 0.771 | 3.044 | 1.549 (0) | 0.590 (16) | 0.253 (16) |
| 32 | late | 0.498 | 1.299 | 0.769 | 3.045 | 1.546 (1) | 0.594 (16) | 0.252 (16) |
| 1 | emoji | 3.737 | 12.402 | 11.679 | 7.495 | 3.125 (0) | 0.940 (14) | 1.562 (0) |
| 1 | layout | 3.740 | 12.381 | 11.655 | 7.488 | 3.125 (0) | 0.942 (15) | 1.558 (0) |
| 1 | ascii | 3.750 | 12.382 | 11.649 | 7.471 | 3.116 (0) | 0.943 (16) | 1.560 (0) |
| 1 | random | 3.746 | 12.389 | 11.643 | 7.461 | 3.105 (0) | 0.941 (16) | 1.558 (0) |
| 1 | late | 3.760 | 12.421 | 11.715 | 7.487 | 3.121 (0) | 0.943 (16) | 1.557 (0) |

* Width whole gave 5 of 80 wins against Rust 64, meeting both thresholds on 0 of 5 inputs.
* Width 4096 gave 2 of 80 wins against Rust 64, meeting both thresholds on 0 of 5 inputs.
* Width 32 gave 1 of 80 wins against Rust 64, meeting both thresholds on 0 of 5 inputs.
* Width 1 gave 0 of 80 wins against Rust 64, meeting both thresholds on 0 of 5 inputs.

## Setup

Medians per operation across 16 batches. Transfer checks a new schedule against a previously verified P64 claim. It excludes the original check, process startup and optional kernel replay.

| Operation | ns per operation |
|---|---:|
| generate32 | 2654.17 |
| type32 | 109.57 |
| binding32 | 22540.10 |
| generate64 | 2456.77 |
| type64 | 633.79 |
| binding64 | 13426.04 |
| full | 13160.42 |
| transfer | 148.00 |
| accelerated | 813.57 |
