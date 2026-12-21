# Four matched controls

[Protocol](CONTROL.md) · [Source](measure.rs) · [Analysis](controls.py)

Each row compares within a single process. Ratios divide linked time by safe Rust time, paired by round. The range spans five per-input medians. All 16 observations per input are included. Wins count strict improvements. The decision column counts inputs meeting both thresholds.

| Run | Layout | Width | Paired ratio range | Wins / 80 | Meet / 5 |
|---|---|---|---:|---:|---:|
| [generic-ordinary](controls/generic-ordinary.csv) | P32 | whole | 0.891–0.914 | 76 | 5 |
| [generic-ordinary](controls/generic-ordinary.csv) | P32 | 4096 | 0.896–0.903 | 78 | 5 |
| [generic-ordinary](controls/generic-ordinary.csv) | P32 | 32 | 1.041–1.049 | 8 | 0 |
| [generic-ordinary](controls/generic-ordinary.csv) | P32 | 1 | 3.044–3.070 | 0 | 0 |
| [generic-ordinary](controls/generic-ordinary.csv) | P64 | whole | 0.858–0.864 | 79 | 5 |
| [generic-ordinary](controls/generic-ordinary.csv) | P64 | 4096 | 0.864–0.868 | 79 | 5 |
| [generic-ordinary](controls/generic-ordinary.csv) | P64 | 32 | 1.299–1.323 | 0 | 0 |
| [generic-ordinary](controls/generic-ordinary.csv) | P64 | 1 | 3.434–3.549 | 0 | 0 |
| [generic-bounded](controls/generic-bounded.csv) | P32 | whole | 1.003–1.021 | 25 | 0 |
| [generic-bounded](controls/generic-bounded.csv) | P32 | 4096 | 1.018–1.026 | 20 | 0 |
| [generic-bounded](controls/generic-bounded.csv) | P32 | 32 | 1.208–1.229 | 0 | 0 |
| [generic-bounded](controls/generic-bounded.csv) | P32 | 1 | 3.221–3.272 | 0 | 0 |
| [generic-bounded](controls/generic-bounded.csv) | P64 | whole | 0.862–0.867 | 80 | 5 |
| [generic-bounded](controls/generic-bounded.csv) | P64 | 4096 | 0.867–0.876 | 78 | 5 |
| [generic-bounded](controls/generic-bounded.csv) | P64 | 32 | 1.314–1.327 | 0 | 0 |
| [generic-bounded](controls/generic-bounded.csv) | P64 | 1 | 4.044–4.075 | 0 | 0 |
| [native-bounded](controls/native-bounded.csv) | P32 | whole | 1.258–1.278 | 0 | 0 |
| [native-bounded](controls/native-bounded.csv) | P32 | 4096 | 1.259–1.268 | 0 | 0 |
| [native-bounded](controls/native-bounded.csv) | P32 | 32 | 1.494–1.534 | 0 | 0 |
| [native-bounded](controls/native-bounded.csv) | P32 | 1 | 3.295–3.345 | 0 | 0 |
| [native-bounded](controls/native-bounded.csv) | P64 | whole | 1.823–1.839 | 0 | 0 |
| [native-bounded](controls/native-bounded.csv) | P64 | 4096 | 1.809–1.854 | 0 | 0 |
| [native-bounded](controls/native-bounded.csv) | P64 | 32 | 2.670–2.868 | 0 | 0 |
| [native-bounded](controls/native-bounded.csv) | P64 | 1 | 4.304–4.350 | 0 | 0 |
| [native-ordinary](controls/native-ordinary.csv) | P32 | whole | 0.895–0.914 | 78 | 5 |
| [native-ordinary](controls/native-ordinary.csv) | P32 | 4096 | 0.900–0.915 | 78 | 5 |
| [native-ordinary](controls/native-ordinary.csv) | P32 | 32 | 1.046–1.063 | 11 | 0 |
| [native-ordinary](controls/native-ordinary.csv) | P32 | 1 | 3.082–3.128 | 0 | 0 |
| [native-ordinary](controls/native-ordinary.csv) | P64 | whole | 1.170–1.193 | 0 | 0 |
| [native-ordinary](controls/native-ordinary.csv) | P64 | 4096 | 1.187–1.196 | 8 | 0 |
| [native-ordinary](controls/native-ordinary.csv) | P64 | 32 | 1.814–1.899 | 0 | 0 |
| [native-ordinary](controls/native-ordinary.csv) | P64 | 1 | 4.150–4.217 | 0 | 0 |

## Whole buffers

Entries are median ns per byte, including the indicated wrapper. Each pair of times comes from the same run.

| Run | Input | P32 | Rust 32 | P64 | Rust 64 |
|---|---|---:|---:|---:|---:|
| generic-ordinary | emoji | 0.912 | 0.766 | 1.020 | 0.889 |
| generic-ordinary | layout | 0.923 | 0.767 | 1.013 | 0.890 |
| generic-ordinary | ascii | 0.941 | 0.776 | 1.020 | 0.914 |
| generic-ordinary | random | 0.922 | 0.775 | 1.020 | 0.898 |
| generic-ordinary | late | 0.939 | 0.773 | 1.019 | 0.900 |
| generic-bounded | emoji | 0.913 | 0.768 | 0.913 | 0.887 |
| generic-bounded | layout | 0.915 | 0.771 | 0.895 | 0.894 |
| generic-bounded | ascii | 0.920 | 0.774 | 0.903 | 0.895 |
| generic-bounded | random | 0.921 | 0.774 | 0.904 | 0.895 |
| generic-bounded | late | 0.923 | 0.774 | 0.905 | 0.892 |
| native-bounded | emoji | 0.916 | 0.764 | 0.722 | 0.419 |
| native-bounded | layout | 0.930 | 0.757 | 0.714 | 0.417 |
| native-bounded | ascii | 0.921 | 0.775 | 0.730 | 0.426 |
| native-bounded | random | 0.920 | 0.776 | 0.731 | 0.425 |
| native-bounded | late | 0.922 | 0.775 | 0.730 | 0.425 |
| native-ordinary | emoji | 0.913 | 0.767 | 1.029 | 0.643 |
| native-ordinary | layout | 0.931 | 0.767 | 1.017 | 0.648 |
| native-ordinary | ascii | 0.934 | 0.787 | 1.037 | 0.673 |
| native-ordinary | random | 0.932 | 0.782 | 1.030 | 0.653 |
| native-ordinary | late | 0.949 | 0.792 | 1.054 | 0.671 |
