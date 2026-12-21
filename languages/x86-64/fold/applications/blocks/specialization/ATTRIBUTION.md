# Separating arithmetic from a native implementation

Does the fixed leaf still help when the compiler gets the same state formula? This follow-up fixes that comparison **after** the original speed result. The separate Rust implementation of the formula was supplied without seeing the timings. It was given the recurrence. This is an attribution check, not an independent discovery.

## Decision before measurement

- Use the same Win64 host and Rust toolchain as [the compact run](README.md). One release binary, overflow checks on, default CPU and linker layout. Retain reference and original functions. Compare the new Rust formula (f), compact Windows leaf (c) and plain Rust switch (p), with the same input, abstract seed zero and packed output. Use opaque inputs and consume results. The formula uses a u64 tally, the switch u32. Both fit the input contract. The wrappers and code layout are part of the measurement.
- Exercise both register conventions for both native implementations, both Rust versions, and an independent delimiter search. Demand agreement on empty and one-byte inputs from every state and each full benchmark input. Validate the linked bytes first. Classify branches in the two compiled loops.
- Use the prior 1 MiB sparse, dense and mixed inputs and the entire unmodified [SQLite 3.50.4](https://sqlite.org/releaselog/3_50_4.html) [amalgamation](https://www.sqlite.org/amalgamation.html). The fourth input was selected before trying the three methods on it. Only raw delimiters count. Quotes, escapes, the preprocessor and language-specific comments have no special status.
- One untimed batch per method, every order twice, second sequence reversed. Eight calls per 1 MiB batch, one per 9,282,866-byte file. Retain all 12 pairs per input, median, range and strict win count. File loading and correctness checks stay outside the timer. The batches on this host do not give independent machine samples.
- If the compact/plain advantage on mixed data also appears for formula/plain, do not credit the whole gain to the leaf. Inspect compact/formula separately. Expect branch-sensitive results for the switch and less variation for both arithmetic versions. No pooled winner or speed claim for other processors.

## Reproduction

Use the [ZIP from SQLite](https://www.sqlite.org/2025/sqlite-amalgamation-3500400.zip) with SHA-256 `1d3049dd0f830a025a53105fc79fd2ab9431aea99e137809d064d8ee8356b032`. The only required member is `sqlite-amalgamation-3500400/sqlite3.c`, SHA-256 `e3f5d6901e7492af4a1fc8c4d745cae84c264942524c3fbfc02b82a5ca8818c8`. Treat it as data. Keep original line endings. After reviewing the four fixed local functions and setting `source` and `out`, run in a binary-safe shell on Windows GNU.

```sh
set -eu
python -IBSO attribution.py "$source"
rustc --edition 2021 -O -D warnings -C strip=none -C overflow-checks=yes attribution.rs -o "$out/test.exe"
python -IBSO layout.py "$out/test.exe"
"$out/test.exe" < "$source" > "$out/fresh.csv"
python -IBSO attribution.py "$source" "$out/fresh.csv"
```

The earlier measure driver now imports its unchanged generator and elapsed-time helper from [timing.rs](timing.rs). Its original sources are available at [the measured revision](https://github.com/KirtusJ/Emperor/tree/8448fbad57bef5bdd65a7f8a5f6fa4f5937ad653/languages/x86-64/fold/applications/blocks/specialization).

## Observations

The [measurement program and input choice](https://github.com/KirtusJ/Emperor/tree/d6dcfab1a46d6e002b075a28b82b9b65c23d99d1/languages/x86-64/fold/applications/blocks/specialization) preceded the [48 timing triples](attribution.csv). Run `python -IBSO attribution.py "$source" attribution.csv` for the published results. The report also checks the input digest, every order, count, final state and batch size. Each run started and finished at state zero. The SQLite data yielded 31,559 completed spans.

| Data | Rust formula ns/B | Compact ns/B | Plain Rust ns/B | Compact / formula | Compact / plain | Formula / plain |
|---|---:|---:|---:|---:|---:|---:|
| Sparse | 6.928 | 6.431 | 4.136 | 0.921 | 1.512 | 1.666 |
| Dense | 6.869 | 6.246 | 2.397 | 0.903 | 2.600 | 2.876 |
| Mixed | 6.886 | 6.241 | 13.379 | 0.910 | 0.474 | 0.524 |
| SQLite source | 6.906 | 6.244 | 4.362 | 0.902 | 1.493 | 1.630 |

Times are medians. Ratios are medians of paired ratios. Lower is faster. The compact leaf beat the formula in 9, 11, 10 and 10 pairs respectively. Every one of those four ranges included values on both sides of 1. Both versions of the formula beat the plain loop on all mixed trials and lost on every other trial. The original mixed-input advantage over the plain loop is largely reproducible in Rust. **For this source file we would choose the plain Rust loop on performance grounds.**

### Linked code

Inspection of the same unstripped Windows GNU executable found different strategies. In the Rust formula, the hot loop at file offsets `0x2170..0x21d1` used `cmove` and `setcc` for the byte and state choices. Its two conditional branches were a carry check after the tally addition and the loop back edge. The carry branch cannot be taken under the length bound. The plain loop used input-dependent jumps, including equality branches following comparisons with 42 and 47. The [linked compact leaf](compact.rs) uses byte predicates without a tally-overflow branch. File offsets depend on this build. For a fresh build inspect the local COFF symbols ending in `attribution4scan` and `reference5plain` and follow the loop edges.

No branch counters were measured. Register choices, tally widths, checked arithmetic, slice validation and call boundaries differ. This experiment does not isolate a compiler penalty or establish that these versions are optimal. The earlier proof applies to the two fixed images within its model. The two Rust algorithms are tested comparators.
