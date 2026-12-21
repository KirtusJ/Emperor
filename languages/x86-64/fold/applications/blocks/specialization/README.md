# Reducing the state update from 113 to 86 bytes

[Objective](PLAN.md) · [Finite search](search.rs) · [Fixed routines](compact.rs) · [Cross-checks](verify.rs) · [Timing program](measure.rs) · [Measurements](results.csv) · [Same formula in Rust and a SQLite source file](ATTRIBUTION.md)

The shorter program used less time than the [first implementation](../README.md) in all 108 paired rounds on the measured computer. It was faster than the [straightforward Rust loop](../reference.rs) in 23. The largest relative benefit came from long strings of mixed bytes. On regular, dense delimiters Rust took much less time. The two algorithms differ. This test alone cannot separate the algorithm from the language or establish a cause in the processor.

[Try the replay-checked stream reader](STREAM.md) to switch between both state representations and both register conventions on the same input.

## What changed

The [program and comparison were frozen before timing](https://github.com/KirtusJ/Emperor/tree/8448fbad57bef5bdd65a7f8a5f6fa4f5937ad653/languages/x86-64/fold/applications/blocks/specialization). The same [four-state requirement](../REQUIREMENT.md), [53-byte receiver table](../blocks.ft01), instruction grammar, types and proof checkers apply. Each image is 27 bytes shorter. The [Windows](windows.bin) and [System V](sysv.bin) functions occupy 121 and 126 bytes. Their [Windows](windows.sf01) and [System V](sysv.sf01) certificates are ten bytes each.

The search works on arithmetic over a 12-entry truth table. The abstract transition cares about a slash, a star and anything else. Only an input slash in the last state emits an event. For a fixed proposed key, all colliding entries must agree on both successor and event.

- Pick two different bit positions in the low five. Encode state 0 as zero and permute the other three states among the three nonzero bit patterns. For each of slash and star, select equality or inequality and scale the bit by 1 through 31 or 255. XOR those results into the stored state.
- Try a direct key test for the event and select the two output bits separately. Each selector starts with the key, its byte negation, one mask or XOR, or one such operation and negation in either order. It can retain the result, mask one output bit, or compare against a constant and scale the resulting bit. Compute comparison constants from the allowable and forbidden sets. The template uses separate lanes for the two outputs.
- Minimize the fixed template's byte count. Break equal costs by the lexicographic order of the declared fields and enum variants. Per key the selectors have independent costs. No other instruction scheduling, sharing or code sequences are searched. This is a proposal generator. It has no authority to accept a program.

Of 245,760 choices, 174,720 had unambiguous outputs on key collisions. Both selectors existed for 494, all within the byte limit. Of those, 35 tied for the lowest cost. The chosen key uses the actual four abstract state numbers. Here brackets give zero or one, multiplication and constants are decimal, and negation wraps at eight bits.

```text
k     = state XOR (13 × [byte = 47]) XOR (255 × [byte ≠ 42])
event = [k = 241]
low   = [(k AND 6) = 2]
high  = [((−k mod 256) XOR 8) ≥ 11]
next  = low OR (2 × high)
```

The expression search and the emitted bytes have different checks. Both ABIs passed static typing, recovered the exact identity certificate and matched every one of 1,024 state-byte transitions. Increasing 11 to 12 changed 254 successors and no single-step event on those inputs. The typed mutation misses the completion in `/*x*/` and fails the representation check. The mutation remained data only.

## State across versions

A saved 2 meant “outside after slash” in the older function. Here it means “inside.” Starting from zero, splitting `/*/` just after the first slash and handing over that byte without translation would report a completed span where there is none. The old stored values 0, 2, 4 and 5 must first be decoded to abstract states 0, 1, 2 and 3. Translation in the other direction uses that same mapping in reverse. Reject a state that cannot be decoded.

Two statically linked compact functions each matched the separate reference on 1,062,880 input and seed combinations through length 11 over the three classes. The test also checked 1,338,448 switches in both directions, using all split points through length 8 and all four states. Each binding performs its own state conversion. Both exact certificate replays succeeded under the separate Lean model.

## Paired elapsed times

Each entry is the median ratio of elapsed times within a round, with minimum and maximum in brackets. Smaller than one favors the compact routine. Every round covers 2 MiB per method, starting in state zero. The source contains the complete generators. All six orders of the three methods occur twice after warming each one. The bindings and state conversion are included. The same buffer is reused within a cell. No round has been dropped.

| Input | Bytes | Compact / original | Compact / plain Rust |
|---|---:|---:|---:|
| dense | 32 | 0.459 [0.451, 0.487] | 2.460 [2.431, 2.591] |
| mixed | 32 | 0.456 [0.369, 0.495] | 2.175 [1.756, 2.248] |
| sparse | 32 | 0.458 [0.440, 0.537] | 1.411 [0.866, 1.647] |
| dense | 4096 | 0.447 [0.443, 0.618] | 2.567 [2.059, 3.444] |
| mixed | 4096 | 0.446 [0.443, 0.524] | 0.950 [0.918, 1.132] |
| sparse | 4096 | 0.447 [0.439, 0.483] | 1.515 [1.297, 1.588] |
| dense | 1048576 | 0.447 [0.443, 0.459] | 2.586 [2.540, 2.645] |
| mixed | 1048576 | 0.447 [0.402, 0.475] | 0.464 [0.424, 0.525] |
| sparse | 1048576 | 0.448 [0.441, 0.544] | 1.504 [1.252, 1.647] |

One Intel Core i5-10210U, x86-64 Windows and rustc 1.100.1 with optimization and overflow checking. The same compiler builds both host wrappers and the Rust loop. The native routine itself has fixed bytes. Clock, memory, code placement, branch history and unrelated host activity vary. No CPU affinity or hardware counters were used. This finite order-balanced run supports a local comparison only. The earlier [cost study](../RESULTS.md) remains a separate result.

## Reproduction

Review the four fixed functions and their pointer contracts first. No received program is called. Use a fresh output directory and [this Splendida checkout](https://github.com/KirtusJ/Splendida/tree/ffca6a5865d4da5fc44bf2aad7613a211dcfb86b). The shell below assumes a Windows GNU target and binary-safe redirects, for example Git Bash with the matching toolchain. Keep fresh observations outside the checkout.

```sh
set -eu
out=$(mktemp -d)
build() { rustc --edition 2021 -O -D warnings -C strip=none -C overflow-checks=yes "$@"; }
build search.rs -o "$out/search.exe"
"$out/search.exe"
build --crate-name emperor_fold --crate-type rlib ../../../src/lib.rs -o "$out/libemperor_fold.rlib"
build --crate-name splendida --crate-type rlib "$SPLENDIDA/src/lib.rs" -o "$out/libsplendida.rlib"
build verify.rs --extern emperor_fold="$out/libemperor_fold.rlib" \
  --extern splendida="$out/libsplendida.rlib" -o "$out/verify.exe"
python -IBSO layout.py "$out/verify.exe"
"$out/verify.exe"
build measure.rs -o "$out/measure.exe"
python -IBSO layout.py "$out/measure.exe"
"$out/measure.exe" > "$out/observed.csv"
python -IBSO report.py
```

[The layout test](layout.py) compares each of the four named linked bodies with its corresponding binary file in the unstripped local test build. The report reads the published CSV. For an independent run place a copy of `report.py` next to the new CSV named `results.csv`. For the [optional kernel check](https://github.com/KirtusJ/Splendida/blob/ffca6a5865d4da5fc44bf2aad7613a211dcfb86b/proof/lean/Streaming.md), build both CheckedRun and Observation. Use the commands from the [original application](../README.md) with the same table and the compact image and certificate paths. The exact positive replies were 193 bytes for Windows and 198 for System V, including the complete expected inputs.
