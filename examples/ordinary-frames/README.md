# Ordinary frames with two P64F bindings

A byte carries a rack size in the high nibble and a pin count in the low nibble. A new frame requires rack 10. A strike completes it. Any other first delivery requires a second byte with exactly the remaining rack. Pinfall must be within the rack. A stream is accepted at a frame boundary, including the empty stream. This exercise covers ordinary frames only. It omits tenth-frame fills, scoring and device state.

The recognizer needs a boundary, ten pending racks and a permanent rejection state. Each of two policies keeps the boundary at 0, a pending rack `r` at `1 + r mod k` and rejection at 7. Use moduli 3 and 4. Two racks in 1 through 10 agreeing modulo both must be equal. Both counters emit on completion. A false rack report can fool either alone. On the first invalid byte at least one counter falls silent forever. Its count is frozen while the other cannot decrease. Their minimum therefore counts complete frames before the error. Whole acceptance requires both final states zero. Never take per-chunk minima and sum them. Preserve both states and both totals across chunks.

[Splendida's proofs](https://github.com/KirtusJ/Splendida/tree/research/ordinary-frames/examples/ordinary-frames) cover the lower bound, the paired observation and separate SysV kernel receipts. This is an opt-in research example. No change to the engine, call interface or admission rules is needed.

The [host test](pair.rs) constructs both checked bindings. It visits all 5,376 outgoing edges of the 21 reachable state pairs and tests all 65,536 two-byte words with and without a split. The two false-positive controls for an isolated counter are `a3 a0` and `a4 a0`. The pair refuses both. [One local trial](observed.txt) on an Intel Core i5-10210U used rustc 1.100.1, Windows x86-64. Over nine interleaved rounds the two passes took a median 32.00 ns per byte against 6.05 for ordinary Rust. These timings exclude construction and validation. The two checked passes cost more. Their advantage here is reuse of the verification rules.

To reproduce from this directory, place a Splendida checkout at `229b72d5b2b566f139eb50a7de7455df45afa2bc` beside Emperor. Use x86-64 Linux or Windows with a supported linker and readable immutable executable text. The following uses POSIX shell syntax.

```sh
set -eu
python3 -IBSO generate.py .
out=$(mktemp -d)
fold=../../languages/x86-64/fold
build() { rustc --edition 2021 -Dwarnings -O -C overflow-checks=yes -C strip=none "$@"; }
build --crate-name emperor_fold --crate-type rlib "$fold/src/lib.rs" -o "$out/libemperor_fold.rlib"
build --crate-name splendida --crate-type rlib ../../../Splendida/src/lib.rs -o "$out/libsplendida.rlib"
pair() { build "$@" --extern emperor_fold="$out/libemperor_fold.rlib" --extern splendida="$out/libsplendida.rlib"; }
pair --crate-name emperor_linked --crate-type rlib "$fold/packed/binding.rs" -o "$out/libemperor_linked.rlib"
pair pair.rs --extern emperor_linked="$out/libemperor_linked.rlib" -L "dependency=$out" -o "$out/test"
"$out/test"
```
