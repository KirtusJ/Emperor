# Checking a shorter byte stream before counting members

[Streaming command](../count.rs) · [Adapter](../rechecked.rs) · [Paired trials](trial.rs) · [First run](timing-first.csv) · [Repeat](timing-repeat.csv) · [Worker grouping in a different application](../../../scatter/Threads.md)

On three previously validated documents, checking a 64-byte reduction with exact word operations was **2.81–3.34× faster** than checking the same reduction byte by byte, including the native count in both timings. The new path lost to direct execution on dense punctuation. The vector C++ control was fastest on every input. The results compare particular implementations on one processor.

## Run the counter

Use a trusted x86-64 Linux or Windows checkout with readable executable text. Run from **the parent members directory** in a POSIX shell with `S` set to an absolute path to [Splendida 509993c](https://github.com/KirtusJ/Splendida/tree/509993cf8542f13bcb55e02d35ac595431868243). On Windows use `.exe` for the executables.

```sh
set -eu
out=$(mktemp -d)
build() { rustc --edition 2021 -Dwarnings -O -C overflow-checks=yes -C strip=none "$@"; }
build --crate-name emperor_fold --crate-type rlib ../../src/lib.rs -o "$out/libemperor_fold.rlib"
build --crate-name splendida --crate-type rlib "$S/src/lib.rs" -o "$out/libsplendida.rlib"
link() { build --cfg member_blocks --extern emperor_fold="$out/libemperor_fold.rlib" --extern splendida="$out/libsplendida.rlib" "$@"; }
link count.rs -o "$out/count"
printf '%s' '{"a":{"b":":"},"a":3}' | "$out/count"
link --test count.rs -o "$out/count-test"
"$out/count-test"
python3 -IBSO race/stream.py "$out/count"
```

Expect `0 3`. The first number is the final lexical state, outside (0), inside a string (1) or awaiting an escaped byte (2). The second counts colons outside strings, including duplicates. Only for independently validated JSON does the latter count members. Even `:::` returns `0 3`. An unfinished string is **reported as state**, with success. Callers needing only complete documents should validate the input separately.

The command holds two 16 KiB buffers. It publishes one line at EOF. Input errors, failed checks or count overflow abort before publication and report an error on stderr. An output error can leave a partial line. Consume only a complete result after successful process exit. The command reads stdin so it works on non-seekable streams. It does not make the source durable or authenticate it.

## Safety and cost

1. [Bind the immutable ER01 leaf](../linked.rs) to its policy. Derive the [Splendida three-symbol law](https://github.com/KirtusJ/Splendida/blob/509993cf8542f13bcb55e02d35ac595431868243/docs/contraction.md#portable-three-symbol-check) from that policy. No new instructions or execution permissions are issued.
2. Propose a reduction for each full 64-byte segment. Keep quotes, backslashes, colons and the first ordinary byte in each run. A run may restart at a segment boundary. Use AVX2 when detected and a scalar alternative otherwise. Above 32 retained bytes, copy the original segment.
3. Check each proposed length, then compare the actual bytes with the original or its exact first-byte projection. The word checker reconstructs classifications from the original in eight groups of eight bytes. It accepts no producer-supplied mask. A partial tail passes through unchanged.
4. Execute the fixed leaf on the approved prefix, pass the state to the next chunk and accumulate the count with overflow checks. An equal count with a different outgoing state can corrupt the next chunk. The [refusal tests](../rechecked.rs) include that case.

The checked observations are **state and count**. Offsets, the reduced bytes as JSON, microarchitectural side effects and constant time are outside the contract. This is one process with trusted buffer lifetimes and native bindings. The receiver does not protect against a malicious producer that can write outside its assigned buffer. Separate source algorithms do not provide process isolation or guarantee that an optimizer preserves two independent computations. The Lean results concern mathematical models of the byte law and its masks. There is no end-to-end machine-code proof.

The [earlier study](../Blocks.md) compared the cost of shortening with direct execution. The new test holds the producer fixed and changes the rechecker. Prior timings serve as context only.

The [Windows build inspection](Release.md) records the reloads and error paths in one particular build. The [trace replay](replay.py) exercises the arithmetic without running that executable. [Triplet.preserve](https://github.com/KirtusJ/Splendida/blob/bb5a3b0bcb70692c9f97ce25a8a306aa4b28ff4b/proof/lean/Splendida/Triplet.lean) connects full-block classifiers to the count and state invariant in the Lean model. CI pins that proof extension. Its Rust sources are unchanged from the measured version.

## Paired measurements

Intel Core i5-10210U, Windows x86-64, GNU Rust 1.100.1, Clang 15.0.1, 22 December 2026. Each cell gives first run / repeat. Times are median nanoseconds per **original** byte. The rightmost column is the median of 16 within-round ratios, so dividing the two displayed medians can give a different answer.

| Input | ER01 direct | Byte check + ER01 | Word check + ER01 | Portable policy | Rust scalar | Rust hybrid | C scalar | C++ vector | Byte / word |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| catalog | 3.240 / 3.057 | 2.308 / 2.195 | 0.807 / 0.758 | 0.461 / 0.423 | 0.976 / 0.898 | 0.130 / 0.128 | 1.181 / 1.164 | 0.104 / 0.099 | 2.81 / 2.89 |
| canada | 3.221 / 3.141 | 1.337 / 1.334 | 0.448 / 0.398 | 0.483 / 0.455 | 0.883 / 0.798 | 0.137 / 0.131 | 1.235 / 1.186 | 0.104 / 0.101 | 3.10 / 3.34 |
| releases | 3.179 / 3.172 | 2.801 / 2.831 | 0.982 / 0.958 | 0.514 / 0.445 | 1.376 / 1.285 | 0.136 / 0.137 | 1.198 / 1.180 | 0.112 / 0.095 | 2.84 / 2.91 |
| dense | 3.407 / 2.991 | 3.650 / 3.221 | 3.560 / 3.251 | 0.463 / 0.415 | 0.978 / 0.873 | 0.175 / 0.106 | 1.363 / 1.113 | 0.111 / 0.070 | 1.01 / 1.00 |
| seam | 3.012 / 3.076 | 2.910 / 2.681 | 2.039 / 2.019 | 1.754 / 1.688 | 1.308 / 1.243 | 1.275 / 1.255 | 1.163 / 1.091 | 0.167 / 0.106 | 1.43 / 1.35 |

The portable control specializes a [three-state policy](https://github.com/KirtusJ/Splendida/blob/509993cf8542f13bcb55e02d35ac595431868243/src/fold/parity.rs) without running the native leaf. The [Rust hybrid](../masks.rs) has a scalar fallback for escape handling. The [C and C++ controls](Build.md) implement the same observable transition directly. C++ handles odd backslash runs with bit masks. These controls do not perform the reduction replay or carry identical evidence. The C++ result shows how much speed a specialized algorithm can still recover. See [Langdale and Lemire](https://arxiv.org/abs/1902.08318) for the use of structural masks in JSON processing. This benchmark times no complete parser.

All paths take the same in-memory byte slices from state zero. Binding, allocation of scratch, file reads, parsing and reporting are outside the timed section. Results are checked inside it. One warm-up per method precedes two cycles of eight rotations of `0 1 7 2 6 3 5 4`. This balances position and within-round predecessors. Each sample uses `max(1, floor(524288 / bytes))` calls. [Rust black_box](https://doc.rust-lang.org/std/hint/fn.black_box.html) discourages optimization of the measurement. It is no guarantee against it. These are shared-machine, warm-input observations. Sixteen samples per run cannot characterize production tail latency.

## Reproduce the comparison

Use the [three pinned files](../STUDY.md) under `data`. With the shell functions above, compile both [controls](Build.md) in `race`, using the **same** `out` directory and omitting the second temporary directory creation. Return to the members directory. The full eight-way comparison requires AVX2 and POPCNT.

```sh
link -C link-arg="$out/scalar.o" -C link-arg="$out/wide.o" race/trial.rs -o "$out/trial"
"$out/trial" --stress
"$out/trial" "$data/citm_catalog.json" "$data/canada.json" "$data/releases.json" > "$out/result.csv"
python3 -IBSO race/check.py "$out/result.csv" --corpus "$data"
python3 -IBSO race/check.py race/timing-first.csv
python3 -IBSO race/check.py race/timing-repeat.csv
```

The stress run made 5,332,032 top-level calls across all eight methods. It checked complete calls and both parts of split calls from all three states, including arbitrary bytes, alignments, marker combinations, chunk edges and long escape runs. Timed controls include a dense array of 32,768 objects and 4,096 escape sequences split across word boundaries. The latter has 20,480 colons but only 12,288 members. The [CSV checker](check.py) verifies all 640 records per run, including ordering, positive durations, states and counts. With `--corpus` it also checks digests and recounts members independently. No speed threshold controls admission.
