# Cost of checked reads on JSON exports

[Member reader](README.md) · [Study program](study.rs) · [All 280 measurements](measurements.csv) · [Recompute](report.py)

## Decision

Keep ordinary replay as the default. Offer the scoped index for sustained scans. On one Windows x86-64 system, preparing the index and checking a repeated 256 MiB corpus reduced median elapsed time from 4.375 to 1.356 seconds. For the 64-byte prefix preparation outweighed the saving in all twenty pairs.

This comparison changes **only the independent checker’s replay path**. Both paths call exactly the same native Emperor program. The study cannot rank Emperor against an optimized JSON library. For example, [simdjson](https://arxiv.org/abs/1902.08318) uses vectorized structural discovery and performs substantially more work than counting occurrences under an input promise.

## Measurement

On 21 December 2026, one logical processor (mask 16) of a Core i5-10210U, Windows 11 x64, rustc 1.100.1, GNU target, optimized with overflow checks. No separate tuning of either path. A single application binding is checked afresh on each traversal. Both paths include binding, table parsing, all native calls, replay, accepting the resulting state and writing one checkpoint per 4 KiB chunk. The indexed path also builds and validates the index once per traversal. File reads, corpus construction, independent reference generation, allocation of the checkpoint vector and comparisons after the clock stops are excluded.

The large test uses 141 documents in a single JSON array, 47 repetitions of the same three exports plus 1,350,764 trailing spaces. It contains 2,115,047 member occurrences. This is a resident repeated workload with just three distinct source documents. Shorter inputs are prefixes and need not be complete documents. Every one of the 65,536 checkpoints on the large input agreed in byte position, member count and lexical state with an untimed independent implementation.

One warm-up pair per length preceded twenty alternating pairs. The primary rule was agreement at all boundaries and at least 10% median reduction for the large case. The table shows median durations, the median of the within-pair time ratios, and the median percentage saved within pairs. These summaries need not divide out exactly.

| Bytes | Ordinary | Indexed | Ratio | Time saved | Indexed wins |
|---:|---:|---:|---:|---:|---:|
| 64 | 7.10 µs | 13.40 µs | 0.532 | −88.12% | 0/20 |
| 1,024 | 22.50 µs | 18.20 µs | 1.242 | 19.47% | 20/20 |
| 4,096 | 71.70 µs | 33.40 µs | 2.153 | 53.56% | 20/20 |
| 16,384 | 268.20 µs | 94.25 µs | 2.848 | 64.88% | 20/20 |
| 65,536 | 1.058 ms | 0.338 ms | 3.131 | 68.06% | 20/20 |
| 1,048,576 | 16.944 ms | 5.262 ms | 3.224 | 68.98% | 20/20 |
| 268,435,456 | 4.375 s | 1.356 s | 3.218 | 68.92% | 20/20 |

The inclusive 10th and 90th percentiles of the primary ratios were 3.103 and 3.256. Repeated reads of one corpus do not supply twenty independent document samples. No universal crossover size is inferred.

## Reproduction

Use the [build and check functions](README.md#run) and paths from the [reader instructions](README.md#evidence). The three inputs are public data stored separately. Download the exact linked files into `out` with the listed names. The verification script checks their digests and parses them locally. Avoid substituting arbitrary inputs into a published timing comparison.

| Input | Bytes | Member occurrences | Raw colons |
|---|---:|---:|---:|
| [citm_catalog.json](https://raw.githubusercontent.com/simdjson/simdjson-data/4197c425e857f0ec38e89822fdd0bd9ea21f4daf/jsonexamples/citm_catalog.json) | 1,727,204 | 25,869 | 25,869 |
| [canada.json](https://raw.githubusercontent.com/simdjson/simdjson-data/4197c425e857f0ec38e89822fdd0bd9ea21f4daf/jsonexamples/canada.json) | 2,251,051 | 8 | 8 |
| [releases.json](https://raw.githubusercontent.com/dotnet/core/3e3ae8f925f839e60c74295b871de8b95b5b5baf/release-notes/8.0/releases.json) | 1,704,395 | 19,124 | 23,416 |

The first two documents alone would also accept a naive colon tally. The third was added to expose this weakness before timing.

```sh
set -- "$out/citm_catalog.json" "$out/canada.json" "$out/releases.json"
check --corpus "$@"
app study.rs -o "$out/study"
"$out/study" "$@" > "$out/measured.csv"
python3 -IBSO report.py "$out/measured.csv"
python3 -IBSO report.py
```

The driver needs memory for a 256 MiB buffer plus input data and traces. It does not change CPU affinity. Set affinity externally if matching the single-processor trial.

## Work required

The task was selected around 18:02 UTC. Both standalone image checks and a three-state certificate passed at 18:04:28, and the optional literal model replays at 18:05:06. Emulation ended at 18:05:53. Native tests passed at 18:08:30. Gate and instruction rules were unchanged. The index is a separately developed optional library facility. The ordinary method also passed.

The [application proof](Proof.lean) began at 18:12:34. The first structural proof passed at 18:13:46, both literal decoded-machine theorems at 18:14:49, the 312-byte comparison at 18:15:56 and the combined document replay at 18:16:51. These are overlapping elapsed times with automation, one task and an already prepared environment. They do not estimate person-hours. Proof of application meaning required additional work even though instruction verification did not change.
