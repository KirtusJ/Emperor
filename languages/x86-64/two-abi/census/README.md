# Which compiler outputs can the receiver check?

[Design](DESIGN.md) · [Source cells](cells.tsv) · [Measured code bytes](extents.tsv) · [Decisions](decisions.tsv) · [Pairs](pairs.tsv)

The receiver accepted **220 of 432** unsigned cases. It refused every unoptimized case and every constant or zero-only case. All 24 separate signed controls fell outside the profile. In this sample, two supported implementations of the same policy under the same calling convention always had the same bytes. Byte equality alone would have found all those matches. The additional information for supported adjacent policies was the **least input that distinguishes them**, including which result to expect from each.

The [cell list and denominators](https://github.com/KirtusJ/Emperor/tree/1204f8ba7512b256a1a542d8788dda61c9336ce1/languages/x86-64/two-abi/census) were fixed before these compilations. The [recognizer](../recognize.rs) and the two plans for [individual](../PLAN.md) and [paired](../PAIRS.md) observations preceded that list. We did not add a spelling after seeing the objects. No submitted code or measured object ran.

## Individual source cells

| Unsigned source group | Cells | Accepted | Outside |
|---|---:|---:|---:|
| Always false or always true | 48 | 0 | 48 |
| True only at zero | 48 | 0 | 48 |
| Other comparisons | 336 | 220 | 116 |
| Total | 432 | 220 | 212 |

Each tool and target combination contributed 55 acceptances in 108 unsigned cells. Level 0 gave 0/72. Levels 1, 2, 3, s and z each gave 44/72. The accepted bodies had either nine bytes (80 cases) or twelve (140). There were just 20 distinct accepted strings, implementing ten limits per convention. Reversing the convention gave a register mismatch for all 220. All 236 outside decisions including signed controls stayed outside on reversal. No covered unsigned implementation gave an incorrect limit.

There is no unsigned inclusive policy for `x < 0`. Those 24 cells retain their place in the primary denominator. The structural probe uses zero and never grants agreement credit. The signed controls use a probe at unsigned 10. Acceptance there would matter because signed −1 and the largest unsigned word have the same bits. An outside result leaves the function's behavior unresolved.

All 456 compilations produced a measurable body. There were zero missing or ambiguous symbols, zero measurement failures and zero code-section relocations. The measured ELF function sizes happened to equal the raw section sizes. The COFF observation was the full raw section by design. There were 114 bodies with a recorded `.eh_frame`, 19 with `.xdata` and `.pdata`, and 323 with none of the tracked sections. No unwind metadata was interpreted.

A separate section extraction with [LLVM objcopy](https://llvm.org/docs/CommandGuide/llvm-objcopy.html) 23.1.5 reproduced all 456 recorded byte strings using `--dump-section` on the recorded name (342 `.text` and 114 `.text.f`). This cross-check uses the chosen section name. It does not independently determine which symbol to measure.

## Pair observations

| Source limits | Convention | All pairs | Identical bytes | Both accepted | Different bytes among those accepted | Checked directions | Errors |
|---|---|---:|---:|---:|---:|---:|---:|
| Same | System V | 1,554 | 1,049 | 595 | 0 | 1,190 | 0 |
| Same | Windows x64 | 1,554 | 1,065 | 595 | 0 | 1,190 | 0 |
| Adjacent | System V | 1,872 | 0 | 600 | 600 | 1,200 | 0 |
| Adjacent | Windows x64 | 1,872 | 0 | 600 | 600 | 1,200 | 0 |

For **994** equal-limit pairs the bytes differed. None had two supported members. This is a substantial coverage limit for checking equivalent compiler output. Among adjacent pairs with two supported members, all 2,400 directions returned the expected first disagreement. For example, when one inclusive limit is 9 and the other is 10, the witness is 10. Each reader must also get the two truth values in the right order. A direct comparison of the known limits already gives that result if the correspondence between source and object is trusted.

[The Rust comparison](decide.rs) checks each decision against [Splendida](https://github.com/KirtusJ/Splendida/blob/2a4c22a95fba50b54ad55c92cf491370f1e36ec7/src/threshold.rs). [The report](report.py) independently reconstructs the pair counts from the cell descriptions, bytes and individual judgments. The readers share a specification. The inputs recur many times, both toolchains use LLVM, and different System V targets agree on only the selected projection. These observations give no estimate of coverage on general programs, no speed ranking and no proof of either compiler.

## Reproduce the decisions

From this directory set `SPLENDIDA` to [the companion checkout](https://github.com/KirtusJ/Splendida/tree/2a4c22a95fba50b54ad55c92cf491370f1e36ec7). Rust and Python alone suffice to replay the tables from the included byte strings. The executable below is a local checker over inert tables.

```sh
set -eu
out=$(mktemp -d)
python3 -IBSO design.py
rustc --edition 2021 -O -D warnings -C overflow-checks=yes \
  --crate-type rlib --crate-name splendida "$SPLENDIDA/src/lib.rs" \
  -o "$out/libsplendida.rlib"
rustc --edition 2021 -O -D warnings -C overflow-checks=yes \
  --extern "splendida=$out/libsplendida.rlib" decide.rs -o "$out/decide"
python3 -IBSO report.py "$out/decide"
```

## Repeat the object measurement

The measured host was x86-64 Windows with Clang 15.0.1 (Windows GNU), rustc 1.100.1 (20ddd0171, LLVM 23.1.5), Python 3.14.7 and pyelftools 0.33. The Windows Rust target used the GNU-hosted compiler. The freestanding target used the MSVC-hosted compiler with the required target libraries. Set the three compiler variables to executable paths. The [build](build.py) saves exact source, return status and compiler output in a new local directory. The [reader](extents.py) expects these trusted, ordinary one-function relocatable objects. It is not an arbitrary object-file validator.

```sh
python3 -IBSO build.py "$out/objects" "$CLANG" "$RUSTC_WINDOWS" "$RUSTC_NONE"
python3 -BO extents.py "$out/objects" "$out/extents.tsv"
cmp "$out/extents.tsv" extents.tsv
```

Different toolchains may produce different bytes. Preserve those separately. To classify a fresh table, use a disposable source copy with that table in place of `extents.tsv`, rebuild the checker and capture its standard output and standard error separately. The distributed report compares both streams byte for byte with the published decision and pair tables. A changed measurement should remain visible.

## Optional kernel replay

With [Splendida at cda43a1](https://github.com/KirtusJ/Splendida/tree/cda43a1117392db486483a6fc644e0ee1eab4232), build the [threshold record module](https://github.com/KirtusJ/Splendida/blob/cda43a1117392db486483a6fc644e0ee1eab4232/proof/lean/Threshold.md) once. From this directory run

```sh
(cd "$SPLENDIDA/proof/lean" && lake build Splendida.ThresholdRecord)
python3 -IBSO replay.py "$SPLENDIDA"
```

[The producer](replay.py) reconstructs all 912 individual queries (two per cell, including controls) and 4,780 directed queries on the eligible pairs. It binds the actual measured bytes, argument register, exact limit and complete decision. Repeated uses share a literal proof. Of the **230 distinct obligations**, 174 excluded both grammars, 20 established a different argument register, 20 established full normal-case correctness and 16 established a least numerical disagreement. All 230 passed the literal Lean 4.19.0 kernel replay. All 5,692 uses were accounted for. A replay success for an exclusion still excludes that function.

The proof concerns the literal judgment in the specified instruction model. The object reader, construction of the corpus, multiplicities, toolchains, operating system and correspondence with physical execution remain outside the theorem. Replaying concrete judgments does not establish correctness of the Rust implementation on unseen input.
