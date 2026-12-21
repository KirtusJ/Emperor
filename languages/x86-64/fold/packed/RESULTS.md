# Replacement counting on short and long reads

[Measurement plan fixed before timing](https://github.com/KirtusJ/Emperor/blob/4cd645afc04d458e7cfea985e692ae88737e07c2/languages/x86-64/fold/packed/MEASUREMENT.md) · [All timings](timings.csv) · [Ratios, wins and medians](ANALYSIS.md) · [Implementation](measure.rs)

**The advantage disappears against the host-tuned safe Rust implementation with a bounded sum.** See the [stronger control](CONTROL.md#result) before using these results to select a path.

For complete buffers, both layouts passed the original comparison against the matching safe Rust loop on this machine. For one-byte reads, neither won a single pair. A reader that already has valid text and needs only a bulk length has little reason to use this interface.

## Whole-buffer measurements

Times below are medians in ns per byte. The wins compare elapsed times in the same round. Lower is faster. No times were excluded.

| Input | P32 | Rust 32 | Wins / 16 | P64 | Rust 64 | Wins / 16 | Rust bulk |
|---|---:|---:|---:|---:|---:|---:|---:|
| Emoji | 0.934 | 1.053 | 14 | 0.789 | 0.908 | 15 | 0.494 |
| W3C layout | 0.911 | 1.004 | 16 | 0.758 | 0.887 | 16 | 0.545 |
| ASCII | 0.920 | 1.019 | 16 | 0.774 | 0.895 | 16 | 0.387 |
| Pseudorandom bytes | 0.920 | 1.025 | 15 | 0.773 | 0.901 | 16 | 8.918 |
| Repeated late failure | 0.918 | 1.028 | 16 | 0.776 | 0.897 | 16 | 1.631 |

P32 won 77 of 80 pairs and P64 won 79 of 80. Each matched comparator has a median time ratio below one and at least 12 strict wins for the linked body on every input. Both layouts won 80 of 80 against the older register-only ER01. In exchange, the reader supplies extra read-only data through a fourth argument and permits byte-dependent addresses.

Rust's [lossy conversion](https://doc.rust-lang.org/std/string/struct.String.html#method.from_utf8_lossy) followed by scalar counting was faster on all three valid inputs. Invalid input can require allocation. The bulk path reports no carry and was timed separately. It is not in the balanced order. Tools like [simdutf](https://github.com/simdutf/simdutf) support other useful contracts including counts assuming valid input. The present data establish no advantage against specialized vectorized implementations.

## Cost of using the interface

* With one byte per call, P64 took about 12 ns per byte against 3.5 ns for Rust 64. With 32-byte calls P64 won 1 of 80 pairs, P32 won 14 of 80. At 4,096 bytes the corresponding figures were 80 and 79. These sampled widths do not determine an exact crossover.
* Building an accepted binding took about 31 µs per operation for either layout, including policy agreement. Generating data took about 3 µs separately. The hot measurements reuse the binding. One-off short jobs can cost more in setup than in the count. See the [complete setup table](ANALYSIS.md#setup).
* Data sizes for P32 and P64 are 1,024 and 2,048 bytes. The matrix uses 4,096. The matching Windows leaf bodies occupy 65 and 62 bytes, with 199 for ER01. In the measured PE file the Rust 32, Rust 64, unscaled and matrix function extents from the [Windows unwind directory](https://learn.microsoft.com/en-us/cpp/build/exception-handling-x64) were 106, 105, 108 and 110 bytes. These sizes exclude callers, external panic paths and most validation. They cannot be added as though they were complete deployment sizes.

## Evidence and alternative explanations

The actual Windows entries matched the three fixed binary files. Decoding the linked text with Capstone 5.0.7 showed a left shift by three in the unscaled loop immediately before selecting a field. The scaled loop performs this seed operation outside the loop. Both loops otherwise used the same load width, bit extraction, overflow branch and back edge. The median paired time ratios of scaled to unscaled Rust were 0.704 to 0.710 on whole buffers. This supports the control dependency explanation on this processor. It cannot isolate alignment or cache effects. The comparison between P32 and P64 changes several variables at once.

The matching Rust loops used an add followed by an overflow branch for each event. Both native bodies use a bit test and add with carry. In each case one event per input byte and a checked 32-bit chunk length bound the count. This makes a Rust loop using explicit modular addition a strong further control. A source-level comparison against one compiler output cannot establish a language ranking.

The run used one Intel Core i5-10210U, Windows x64, rustc 1.100.1 (20ddd0171), LLVM 23.1.5, x86_64-pc-windows-gnu, default target features, optimization and overflow checking. No frequency locking, process affinity or independent machines. A [compiler barrier](https://doc.rust-lang.org/std/hint/fn.black_box.html) discourages unwanted reuse. The advertised observations are descriptive. The rounds are not independent population samples. No bit-exact timing reproduction is expected.

## Repeat

A fresh build measures P32F and P64F with load fences. The archived comparison above used P32 and P64. The two analyses reject each other’s schedule labels. The current build cannot reproduce the original instruction stream or its timings.

Use the [parent build](README.md#try-a-count) up to and including the reader in the same shell. Store [the two named external files](MEASUREMENT.md#data-fixed-before-timing) as `emoji.data` and `layout.data` without conversion. If an upstream file changes, the input builder refuses the comparison. Python 3.10 or newer suffices for the test tools. No external datasets are included here.

```sh
python3 -IBSO fixtures.py emoji.data layout.data "$out/inputs"
program --extern emperor_linked="$out/libemperor_linked.rlib" measure.rs -o "$out/measure"
"$out/measure" --check "$out/inputs"
"$out/measure" --time "$out/inputs" > "$out/run.csv"
python3 -IBSO analyze.py --fenced "$out/run.csv" > "$out/report.md"
python3 -IBSO analyze.py
python3 -IBSO audit_data.py
```

For local instruction inspection, also compile the runner with `--emit=asm` to a separate file. Function layout and code generation vary by toolchain. The optional timing program reads local test fixtures only. Its preflight compares all 2,048 single-byte transitions, both packed cursors including empty reads, the derived data and the checked ER01 profile. It checks full counts and carry before timing. The pseudorandom file ends in state 1. The other four end in state 0.

The [analysis](analyze.py) checks the order, input lengths, repetition counts, output values and complete 2,736-row schedule before regenerating the tables. The [negative controls](audit_data.py) cover dropped, added, reordered, duplicated and malformed records. These checks cannot authenticate elapsed times or determine machine load. The SHA-256 of the recorded CSV is `dd2d8800882bad431fa58b798f95924b6b405d6bac452aecf984e81f7e531c6a`.
