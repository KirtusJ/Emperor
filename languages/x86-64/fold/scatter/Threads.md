# Scheduling EW01 worker groups

[Indexer](README.md) · [Adapter](parallel.rs) · [Tests](parallel_tests.rs) · [Earlier timings](Measurements.md) · [Paired observations](samples/threads.csv)

`--jobs N` still selects 1 MiB input batches. Each nonempty batch has `w = min(N, input length)` logical pieces. The caller now runs the last group of pieces. At most `N - 1` additional threads run per call. With one group the caller executes all pieces without creating a thread or reserving a vector of join handles. Empty input still returns the incoming state and zero events.

## Grouping and checks

For a batch of `n` bytes, compute `p = max(1, floor(n / budget))`. A group contains `ceil(w / p)` consecutive pieces, with any smaller remainder on the caller. This gives at most `min(w, p)` executing threads including the caller. For example, seven pieces with a budget for three threads run in groups of three, three and one.

| Mode | Bytes budgeted per thread | First possible extra thread |
|---|---:|---:|
| Structural (`index`) | 24 KiB | 48 KiB |
| Replay (`verify`) | 16 KiB | 32 KiB |

Replay evaluates the policy again for every input byte and checks the unused scratch suffix. The lower budget lets this heavier work use a second thread sooner. Both budgets are heuristics. Trials with the same budget for both modes showed a tradeoff. Several replay cases slowed just below 64 KiB with a 32 KiB budget. A 16 KiB budget sometimes spent more time starting threads on structural calls at 32 KiB.

The cut at piece `k` stays at `k * floor(n / w) + min(k, n % w)`. Group boundaries use the same cuts for disjoint scratch slices. Each piece keeps its own starting state, native call, sentinel fill, count and exit checks, local ordering and range checks, and requested audit. A failure leaves publication disabled. A caught unwind affects its own piece and the group still visits later pieces. The coordinator joins every successfully launched thread. A launch failure takes precedence. Otherwise the first piece error in source order wins. Only complete success reaches the original ordered compaction and output capacity check.

[Tests](parallel_tests.rs) inspect the actual thread identities on both sides of the thresholds, including the caller and a 32-piece case. They exercise uneven groups, simultaneous failures, corrupted suffixes, false events, caught panics, independent callers, and destination guard slots. The panic checks require unwinding. The resource limits and distinction between structural checks and independent replay in the [indexer contract](README.md#process-a-large-file-with-multiple-workers) still apply.

## Timing controls

[The paired benchmark](worker_bench.rs) links [the original adapter](https://github.com/KirtusJ/Emperor/blob/473ffee04430c64282e1ab010e7dc5d08f30a5de/languages/x86-64/fold/scatter/parallel.rs) and the current adapter to the same bound native index in one process. It reuses the [mixed input generator](Measurements.md#parallel-costs), buffers, worker request and audit. Each pair times one `positions` call per adapter. Resetting the buffers and checking the complete destination, count and state against the specialized Rust implementation happen outside the timer. One warmup pair precedes ten recorded pairs with alternating order per configuration.

The [sample](samples/threads.csv) contains 3,300 pairs across three tasks, eleven sizes, five worker requests and two audits. It was recorded on shared Windows x86-64 hardware with rustc 1.100.1, GNU target, optimization and overflow checks enabled. The desktop scheduler, caches, CPU frequency and other workloads were uncontrolled. Each entry below is the median of ten original/current elapsed time ratios with **four requested workers**. Above one favors the current adapter.

| Bytes | LF | Gzip | QA | LF replay | Gzip replay | QA replay |
|---:|---:|---:|---:|---:|---:|---:|
| 64 | 440.516 | 298.576 | 217.196 | 306.092 | 246.175 | 143.741 |
| 16384 | 4.596 | 3.083 | 2.305 | 2.894 | 2.256 | 1.704 |
| 32767 | 2.326 | 1.678 | 1.617 | 1.719 | 1.200 | 1.117 |
| 32768 | 2.484 | 1.597 | 1.316 | 1.305 | 1.358 | 1.155 |
| 49151 | 1.797 | 1.252 | 1.007 | 1.296 | 1.188 | 0.998 |
| 49152 | 1.229 | 1.222 | 1.171 | 1.066 | 1.141 | 1.064 |
| 65535 | 1.270 | 1.408 | 1.027 | 1.030 | 1.150 | 0.935 |
| 65536 | 1.197 | 1.128 | 1.010 | 1.069 | 0.932 | 1.142 |
| 98304 | 1.218 | 1.169 | 1.149 | 1.028 | 1.022 | 1.129 |
| 262144 | 1.139 | 0.982 | 1.059 | 1.059 | 1.078 | 1.034 |
| 4194304 | 0.983 | 0.992 | 0.990 | 0.997 | 1.022 | 1.012 |

Across all worker requests, 308 of the 330 medians exceeded one in this run. The clearest gains were on short calls. At 16 KiB and four requested workers the original took 2.305–4.596 times as long for structural checks and 1.704–2.894 times as long with replay. At 64 bytes individual timings are especially sensitive to clock resolution. Some larger cases slowed, including gzip replay at 64 KiB with four workers (0.932) and at 4 MiB with 32 (0.900). These observations give no portable crossover or expectation of a large-batch speedup. They compare the two adapters on preallocated buffers. The [older study](Measurements.md) includes separate direct and specialized Rust controls.

## Reproduce

From this directory, run the [build commands](README.md#run-the-indexer) through the definition of `stream`. Use a checkout containing the earlier revision.

```sh
git show 473ffee04430c64282e1ab010e7dc5d08f30a5de:languages/x86-64/fold/scatter/parallel.rs > "$out/before.rs"
viewer --crate-name emperor_before --crate-type rlib "$out/before.rs" -o "$out/libemperor_before.rlib"
stream --cfg paired --extern emperor_before="$out/libemperor_before.rlib" worker_bench.rs -o "$out/pairs"
"$out/pairs" > "$out/pairs.csv"
```

To check the saved grid and print the same ratios, run the following with Python 3. Substitute `"$out/pairs.csv"` to inspect a new run. The grid check validates the pair counts, order and agreement of reported results. Only running the executable compares each destination.

```sh
python3 -IBS - samples/threads.csv <<'PY'
import csv, itertools, statistics, sys
cases = ("lines", "gzip", "pixel")
sizes = (64, 16384, 32767, 32768, 49151, 49152, 65535, 65536, 98304, 262144, 4194304)
widths = (1, 2, 4, 8, 32)
audits = ("Structural", "Replay")
runs = range(1, 11)
ratios, results = {}, {}
with open(sys.argv[1], encoding="ascii", newline="") as f:
    rows = csv.DictReader(f)
    assert rows.fieldnames == "case size workers audit round before_first before_ns after_ns result".split()
    for row in rows:
        assert None not in row and None not in row.values()
        c, a = row["case"], row["audit"]
        n, w, r, old, new, result = (int(row[k]) for k in
            ("size", "workers", "round", "before_ns", "after_ns", "result"))
        key = c, n, w, a, r
        assert key not in ratios and old > 0 and new > 0
        assert row["before_first"] == ("true" if r % 2 == 0 else "false")
        assert 0 <= result >> 32 <= int(c != "lines") and (result & 0xffffffff) <= n
        assert results.setdefault((c, n), result) == result
        ratios[key] = old / new
assert ratios.keys() == set(itertools.product(cases, sizes, widths, audits, runs))
scores = {(c, n, w, a): statistics.median(ratios[c, n, w, a, r] for r in runs)
          for c, n, w, a in itertools.product(cases, sizes, widths, audits)}
print(sum(x > 1 for x in scores.values()), "of", len(scores), "above 1")
for n in sizes:
    print(n, *(f"{scores[c, n, 4, a]:.3f}" for a in audits for c in cases))
PY
```
