# Reading a byte stream with interchangeable native functions

`stream` reads standard input in bounded chunks. It reports the number of raw disjoint spans from `/*` to `*/`, the byte count and the final abstract state. It is a binary scanner. It does not parse C or assign any meaning to quoted text. Only the four fixed, reviewed symbols in this build can be called.

```text
$ printf '%s' '/*/' | ./stream 1
replayed bytes=3 completed=0 state=2
$ printf '%s' '/**/' | ./stream 1
replayed bytes=4 completed=1 state=0
```

The optional argument bounds each read (1–65,536 bytes, default 16,384). Supply bytes through a pipe or file without text transcoding. A short read counts as one piece. On a read, binding or replay error the application fails without printing a completed count. Standard output itself can fail after a partial write.

## What the example exercises

The reader alternates original Windows, compact System V, original System V and compact Windows bodies. Both conventions are called in process using Rust's explicit x86-64 ABIs. This order is a deliberate stress condition. It does not suggest swapping functions is faster.

- The static checker screens all four images for the requested ABI. The [receiver](https://github.com/KirtusJ/Splendida/blob/ad055a511caebfafc5d9f7fd3070d49b124a8d87/docs/stream.md) separately checks the images, the selected [transition table](../blocks.ft01) and each [representation](README.md).
- At each call the application matches the ABI, [linked image address and length](../../../LeafBindings.md), and state range to a known symbol. A separate copy of the same bytes cannot select that symbol. Splendida translates through the common abstract state. Copying the raw number can make `/*/` appear complete.
- The reader uses `Stream`. It also walks the table on each input and checks the native result before accepting the chunk. This costs a second traversal. The [timed leaf study](ATTRIBUTION.md) excludes that cost. No timing there describes this reader.
- The [composition theorem and test](https://github.com/KirtusJ/Splendida/blob/ad055a511caebfafc5d9f7fd3070d49b124a8d87/proof/lean/tests/Switch.lean) connect any number of admitted pieces to the block rule. The Lean result is conditional on the instruction model. The Rust binding, linker and host are trusted separately.

## Build on x86-64 Linux or Windows

Use a reviewed checkout of [Splendida](https://github.com/KirtusJ/Splendida/tree/d76af5af876d1e7447d71d0b944a60e5afd4fa5e) at `SPLENDIDA`. The library is built directly with Rust, without the optional Lean replay. In a binary-safe shell, from this directory, put fresh output in a directory of your choosing. Set `suf=.exe` on Windows.

```sh
set -euo pipefail
suf=${suf:-}
out=$(mktemp -d)
build() { rustc --edition 2021 -Dwarnings -O -C overflow-checks=yes -C strip=none "$@"; }
build --crate-name emperor_fold --crate-type rlib ../../../src/lib.rs -o "$out/libemperor_fold.rlib"
build --crate-name splendida --crate-type rlib "$SPLENDIDA/src/lib.rs" -o "$out/libsplendida.rlib"
driver() { build stream.rs --extern emperor_fold="$out/libemperor_fold.rlib" --extern splendida="$out/libsplendida.rlib" "$@"; }
driver --test -o "$out/control$suf"
driver -o "$out/stream$suf"
"$out/control$suf"
python -IBSO stream_test.py "$out/stream$suf"
```

For a local unstripped Windows GNU build, also run `python -IBSO layout.py "$out/stream.exe"` and the same command for `control.exe` **before** running them. This compares each named linked body with the corresponding file. The [five-reader check](../../../LeafBindings.md#check-a-build) also covers unstripped Linux ELF builds.

## Local observations

The Windows GNU build passed the four-symbol comparison in both executables. The [tests](stream.rs) exercised 16 ordered pairs of images, four prefix states and 256 second-piece bytes, with an empty piece at the handoff (16,384 cases). They also inject interrupted reads, short reads and an input error after progress.

The [process test](stream_test.py) accepts an optional second argument, the exact SQLite source from [the comparison](ATTRIBUTION.md). It checked 54 fixture runs, 9 rejected sizes and 3 file runs (requested reads of 127, 4,093 and 65,536 bytes). All three file runs yielded 31,559 completed spans and state zero in 9,282,866 bytes. The reader makes no assertion that the operating system supplied the intended file or that an input stream will end.
