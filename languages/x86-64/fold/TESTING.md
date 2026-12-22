# Comparing the two Rust receivers

[Seeded programs and optional emulation](cross/Random.md) · [Linked entry points](LeafBindings.md) · [Generated programs](synthesis/README.md) · [Circuit tests and controls](circuit/README.md)

Use separate, trusted checkouts of Emperor and [Splendida at the tested revision](https://github.com/KirtusJ/Splendida/tree/3308da36d0a61936a42b1e9d6bcde926e40e100f) side by side. From this directory on x86-64 Linux, using Rust 1.100.1, run the following. The same test runs under Windows with a native output name. These rules are optional interoperability tests. The checker itself has no dependency on Splendida.

```sh
mkdir -p target
peer=../../../../Splendida
rustc --edition=2021 -O -Dwarnings -C overflow-checks=yes --crate-name emperor_fold --crate-type rlib src/lib.rs -o target/libemperor_fold.rlib
rustc --edition=2021 -O -Dwarnings -C overflow-checks=yes --crate-name splendida --crate-type rlib "$peer/src/lib.rs" -o target/libsplendida.rlib
rustc --edition=2021 -O -Dwarnings -C overflow-checks=yes cross/check.rs \
  --extern emperor_fold=target/libemperor_fold.rlib --extern splendida=target/libsplendida.rlib -o target/cross
target/cross
```

The [driver](cross/check.rs) treats every candidate as data. Emperor decodes a list of operations with a type environment. Splendida processes all inputs of one row at once while checking the instruction forms. They share a written specification and development context. They do not share the parsing or evaluation implementation.

## Decision comparison

The Splendida side is given a valid one-state table and map. A step mismatch means it accepted the instruction shapes but the semantics did not match the chosen table. Count this as structural acceptance only. With this convention the two readers agreed on each of the following records on the Windows GNU host.

| Population | Records | Accepted as typed |
| --- | ---: | ---: |
| Every single-byte replacement by a different value in the six fixtures | 102,765 | 4,294 |
| Field variations in small constructed functions | 272,384 | 392 |

The second population varies register fields, group digits, conditional results and immediate values for both conventions. Some records can coincide. They are neither unique programs nor a sample from a specified distribution. Acceptance of a changed file need not preserve its meaning.

## Testing unsigned equality against the processor

[setbe.rs](cross/setbe.rs) links four fixed, immutable leaves, one for each EF01 and ER01 calling convention. Each adds the unsigned predicate `byte ≤ seed` to the count and leaves the seed unchanged. The executable verifies its text aliases, bytes and padding. Emperor derives every predicted transition and Splendida must accept that exact table under the identity map. The test compares the complete return word with both the predicted word and a separately stated predicate. It accepts no program input.

Run after the builds above on an x86-64 host with readable text.

```sh
rustc --edition=2021 -O -Dwarnings -C overflow-checks=yes cross/setbe.rs \
  --extern emperor_fold=target/libemperor_fold.rlib --extern splendida=target/libsplendida.rlib -o target/setbe
target/setbe
```

Each leaf was called on all 65,536 seed and byte pairs on Windows x86-64. All 262,144 calls matched, including all equality cases and the sign boundary. Interpreting the inputs as signed would disagree 32,768 times per leaf.

To see the limit of comparing models, build scratch copies of the two libraries with the following substitutions, holding both drivers and the four literals fixed.

| Library | File | Substitute |
| --- | --- | --- |
| Emperor | `src/body.rs` | `Relation::AtMost => left < right,` for `Relation::AtMost => left <= right,` |
| Splendida | `src/fold/native.rs` | `0x96 => borrow,` for `0x96 => borrow \|\| zero,` |

The comparison in `cross/check.rs` failed for either isolated substitution but passed with both. The processor test failed with **256 disagreements per leaf** when both libraries were wrong, starting at seed and byte zero. This establishes detection of that specific shared mistake. It leaves generated bodies, multi-byte histories, register preservation, table loops and processor effects outside this control. The checked examples execute ordinary native code in the test process. Only the four literals are linked. No generated pages or caller-provided machine code are executed by this driver.

## Transition comparison

For each of the six examples and 256 deterministically constructed functions the driver converts the first implementation's entire step function to a canonical FT01 table over all 256 states. The second implementation must agree for every state and input byte, including those unreachable from zero. A final-row policy edit must produce a step disagreement. The generated bodies alone give 16,777,216 compared transitions. The examples add 393,216.

The comparison observed no disagreement. It cannot rule out a shared error or establish a general refinement between the Rust implementations and [the Lean reader](https://github.com/KirtusJ/Splendida/blob/01aaf9d28d2a977274122fa7701cdd4b26b977e3/proof/lean/Streaming.md). Decoder agreement, the finite machine tests and the conditional theorems answer different questions.

## Distinguishing a wrong count from a different state encoding

[Splendida's count-only mode](https://github.com/KirtusJ/Splendida/blob/2a4c22a95fba50b54ad55c92cf491370f1e36ec7/docs/observation.md) provides a separate question. With the Splendida revision `2a4c22a95fba50b54ad55c92cf491370f1e36ec7` rebuild both rlibs as above, then run the following in this directory.

```sh
rustc --edition=2021 -O -Dwarnings -C overflow-checks=yes cross/observe.rs \
  --extern emperor_fold=target/libemperor_fold.rlib --extern splendida=target/libsplendida.rlib -o target/observe
target/observe
```

The [comparison](cross/observe.rs) explores the reachable pairs of states directly, using Emperor for the program step and mathematical functions for the receiver. Splendida sees only a canonical table and the inert program. It cannot use the functions, the product search or its expected output. The comparison replays the exact witness when one is returned.

| Family | Cases | Equal counts on every prefix | Different | Strict SF01 map found |
| --- | ---: | ---: | ---: | ---: |
| Low bits retained by each side and observed by both | 729 | 321 | 408 | 81 |
| Alternative resets for an incrementing byte counter | 256 | 1 | 255 | 1 |
| Independent history and clock, no event | 1 | 1 | 0 | 0 |

In the first family each of three bit widths runs from 0 through 8. The receiver and implementation save possibly different low portions of each byte. Both emit when a common mask applied to the saved portion is zero. Any first disagreement appears at position 2. For the counters the receiver goes to a specified byte after 255, the implementation wraps to zero, and both emit on leaving 255. A reset to 1 gives the latest first difference at 511. The last test reaches all 65,536 pairs. Its implementation's state is length modulo 256, while the receiver stores the previous byte.

All 986 decisions agreed. Each supplied distinguishing word had the length of a shortest word in this comparison. The count receiver only requires a first mismatch at the end of the supplied word. It does not promise shortest witnesses. The 323 equal cases include 241 without a strict map. These counts reflect a designed test set, with no inference about a population of ordinary programs.
