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
