# Counting Unicode scalars in a byte stream

[Receiver requirement](REQUIREMENT.md) · [Why counting lead bytes fails](BASELINE.md) · [Instruction profile](../../REGISTER.md) · [Timing plan](MEASUREMENT.md) · [Observations](raw.csv)

The [desktop reader](count.rs) prints the number of Unicode scalar values a replacement decoder would produce, including an initial BOM. It consumes raw bytes on standard input and prints one decimal number after EOF. It works even if a read ends partway through a sequence. It neither validates text for subsequent use nor reports a grapheme count.

Two native bodies implement one policy, [Windows x64](windows.bin) and [System V AMD64](sysv.bin). Both use integer instructions, require no data table, and read each byte once. Their lengths are 199 and 201 bytes including control flow and return. The reader alternates two *fixed* implementations at read boundaries and independently replays each chunk in Splendida. Only a matching count and carry advance the cursor. The [raw throughput measurements](measure.rs) omit that extra replay.

## Try the reader

Use an x86-64 Linux or Windows machine and a reviewed checkout of [Splendida](https://github.com/KirtusJ/Splendida/tree/d76af5af876d1e7447d71d0b944a60e5afd4fa5e) with ER01. Run from this directory in a POSIX shell on Linux. On Windows, use the equivalent executable names and binary-preserving pipes. The ordinary reader needs Rust and its linker. It uses no third-party crates, Python or Lean. The example assumes the repositories are siblings.

```sh
set -eu
sf=../../../../../../Splendida
out=$(mktemp -d)
build() { rustc --edition 2021 -O -Dwarnings -C overflow-checks=yes -C strip=none "$@"; }
build --crate-name emperor_fold --crate-type rlib ../../src/lib.rs -o "$out/libemperor_fold.rlib"
build --crate-name splendida --crate-type rlib "$sf/src/lib.rs" -o "$out/libsplendida.rlib"
driver() { build --extern emperor_fold="$out/libemperor_fold.rlib" --extern splendida="$out/libsplendida.rlib" "$@"; }
driver count.rs -o "$out/count"
driver --test count.rs -o "$out/tests"
driver compare.rs -o "$out/compare"
"$out/tests"
"$out/compare"
printf '\360\237\220\247\340\200' | "$out/count"
```

Expect 3 on the last command. The penguin is one scalar, then E0 and 80 each need a replacement. [The binding](fixed.rs) emits the two reviewed binary fixtures at compile time. [Link checks](../../LeafBindings.md) compare addresses, extents and bytes before the receivers check the linked slices. Recheck the linked symbols whenever rebuilding. [layout.py](layout.py) supports the unstripped Windows GNU test builds.

### Proof and model checks

```sh
cargo build --manifest-path ../../Cargo.toml --release --offline --locked
cargo build --manifest-path "$sf/Cargo.toml" --release --offline --locked
python3 -IBSO cli.py ../../target/release/emperor-fold "$sf/target/release/splendida-fold" "$out/count"
python3 -IBSO kernel.py "$sf"
```

The CLI commands assume default Cargo output paths. Pass raw data files after the reader to compare counts against Python replacement decoding. The last command also requires the Lean toolchain specified by Splendida. From its checkout the manual replay command is `lake env lean -s 64000 --run FoldReplay.lean er01 sysv TABLE IMAGE < MAP > RECEIPT` in `proof/lean` after building `Splendida.RegisterProof` and `Splendida.Observation`. The receipts require exact inputs. Run [processor.py](processor.py) separately with Unicorn 2.1.4 for the processor model.

## Why an event can precede a decoded scalar

The [policy source](contract.rs) builds the [FT01 table](scalars.ft01) independently of the native arithmetic. It uses [UTF-8 decoding with replacement](https://encoding.spec.whatwg.org/#utf-8-decoder) and the [Unicode maximal subpart rules](https://www.unicode.org/versions/Unicode17.0.0/core-spec/chapter-3/). Each prefix decomposes into finished scalar or error units followed by at most one unfinished valid prefix. Count that unfinished prefix as one eventual unit. At EOF it would need one replacement.

A legal continuation extends or finishes the pending unit without changing its contribution. Every other byte starts one new unit. A broken pending prefix still contributes exactly one replacement. The breaking byte is classified as a fresh start, including when it is itself an invalid singleton. This inductive argument explains why one event per byte suffices even though a decoder emitting actual text might need two outputs on a byte. No special flush event is needed. For example `E0 80` counts two, while `ED 9F` counts one and can still be completed by `BF`.

The carry has eight values. Value 0 is neutral. Values 1, 2 and 3 require that many ordinary continuations. Values 4, 5, 6 and 7 require the first continuation after E0, ED, F0 or F4 respectively. This excludes overlong encodings, surrogates and scalars above U+10FFFF from a single unit.

| Start byte as hex | Value | Acceptable next byte | State after acceptance |
| --- | ---: | --- | ---: |
| 41 | 0 | none | — |
| C2 | 1 | 80–BF | 0 |
| E1 | 2 | 80–BF | 1 |
| F1 | 3 | 80–BF | 2 |
| E0 | 4 | A0–BF | 1 |
| ED | 5 | 80–9F | 1 |
| F0 | 6 | 90–BF | 2 |
| F4 | 7 | 80–8F | 2 |

The [159-byte body](windows.bin) first prepares the fresh-start value S in Z via banks selected at C2, E0 and F0. With low nibbles first, the words are `1111111111111111`, `2252222222222224`, `0000000000073336` in hex. An inverted window at 80 with shift 4 and mask `5E5E6EAE` sets X on a miss. The tally adds X. The substitution word `22112100` yields the acceptance successor C in Y. The ordinary suffix selects `C XOR ((S XOR C) AND (−X mod 256))`. The Windows and System V witnesses [here](windows.sf01) and [here](sysv.sf01) use identity encoding.

## State lower bound

Assume deterministic byte steps with a control state and an integer tally, with no previous input accessible. The reported count at termination is tally plus a fixed correction per control state. Each one-byte prefix in the table has report 1. Append `80 80 80` or `A0 80 80`. The two additional counts, in row order, are

```text
(3,3) (2,2) (1,1) (0,0) (3,1) (1,3) (3,0) (0,3)
```

No two prefixes can share a control state. With identical reports and state, both would have the same tally, and deterministic continuation would give the same two answers. This works even if the transition reads the tally. Eight states suffice by the construction above. Allowing an extra register or reporting a function such as `tally / 8` could hide the state elsewhere. The bound is on information in this specific interface. It is not an instruction or execution-time bound. See [the native test](count.rs) for the finite witnesses.

## Scope of the evidence

- All 1,112,064 Unicode scalar encodings and every nonempty prefix passed on both calling conventions. So did all 65,536 byte pairs from all eight states, the 32,768 partitions of a 16-byte valid and malformed mixture, a wrong reported carry, and a failed read. The independent scalar-count check uses Rust replacement decoding. The processor run covered 131,968 calls with register and data read checks.
- The two Rust evaluators agreed on 102,000 one-byte edits. The shape or type check excluded 84,630. Another 17,338 were well typed but failed the supplied transition claim. The other 32 preserve it. All 400 proper prefixes and all 7,140 one-byte edits of the representation witnesses failed the relevant check.
- Of the 32 equivalent mutations, changing the low nibble of C(0) is unobserved because state zero never accepts. That accounts for 15 per ABI. The remaining edit per ABI changes the AND destination. A miss still selects S. On a hit the modified formula returns S XOR C, equal to C because every accepted byte lies in 80–BF and has S = 0. Transition agreement therefore cannot establish byte identity.
- An E0 classifier edit passes static checking and changes the successor from 4 to 5 at neutral state, byte E0. The input E0 80 then undercounts. No altered program was executed.
- Both exact decoded claims replayed through the Lean kernel. System V produced a 511-byte receipt, Windows 509. Seven negative inputs per ABI gave no receipt. The claim concerns the supplied policy. Its match to Unicode, instruction meaning, loader and processor behavior and the Rust implementation remain separate obligations.

## Extension cost

[Profile and application commit](https://github.com/KirtusJ/Emperor/tree/3ddf44842cf40ab628ddf69b594f6fb3ea3fd526/languages/x86-64/fold) · [Independent verifier commit](https://github.com/KirtusJ/Splendida/tree/d76af5af876d1e7447d71d0b944a60e5afd4fa5e)

The existing rule set could not directly express this construction. The [shortcut](BASELINE.md) was insufficient. ER01 adds a new traversal and three compound rules. It reuses the ordinary register typing rules, FT01 representation, SF01 witness, per-state comparison, count packing, streaming cursor API and generic agreement argument. It incurs real decoder and proof cost.

| Tracked source, comparing the commits above to their pre-application mains | Lines added | Lines removed |
| --- | ---: | ---: |
| Emperor `languages/x86-64/fold/src` against [d6fa8f4](https://github.com/KirtusJ/Emperor/tree/d6fa8f49d7f70892b09cc9c5efd36f302ce4c196) | 298 | 37 |
| Splendida `src` against [ad055a5](https://github.com/KirtusJ/Splendida/tree/ad055a511caebfafc5d9f7fd3070d49b124a8d87) | 234 | 20 |
| Splendida `proof/lean` against the same base | 420 | 4 |

These are `git diff --numstat` counts, including comments, CLI wiring and formatting, excluding application, fixtures and integration tests. They measure review surface imperfectly. The workload was suggested at 14:25:20 UTC and the register factorization considered before the requirement was committed. On 21 December 2026 the timed implementation window from 15:12:02 UTC to the first verified public-data counts at 15:26:27 took 14 min 25 s. The two profile commits were fixed by 15:33:08, 21 min 06 s after the start. The earlier design work was interleaved with other work. Neither duration is an estimate of human labor or total engineering hours. The verifier cost is substantial compared with [an earlier application](../blocks/RESULTS.md) that fit an existing profile. A separately held-out workload is needed to evaluate reuse.

## Measurements

The [plan](MEASUREMENT.md) predates the timing run. The two stream controls were a branching Rust scanner and a Rust 4 KiB transition matrix. The standard-library bulk result does not expose a carry. It may allocate on errors. The entries are median nanoseconds per byte across 12 paired rounds. The last column is the number of rounds ER01 took less time than the matrix.

| Input | ER01 | Branch | Matrix | Lossy + count | ER01 faster |
| --- | ---: | ---: | ---: | ---: | ---: |
| Emoji tests | 2.971 | 2.107 | 2.052 | 0.678 | 0/12 |
| Japanese layout HTML | 3.062 | 2.078 | 2.083 | 0.774 | 0/12 |
| ASCII | 3.022 | 2.101 | 2.106 | 0.596 | 0/12 |
| Pseudorandom bytes | 3.111 | 4.157 | 2.232 | 9.743 | 0/12 |
| Repeated late error | 3.117 | 2.000 | 2.194 | 2.000 | 0/12 |

Register-only ER01 lost to the matrix in 60 of 60 pairs. It beat the branch control in 14 of 60, including 12 of 12 on pseudorandom bytes. Its advantage here is a smaller set of authorized data reads. Separate in-process medians were 319 ns for type checking, 39.6 µs for search including its own checks, 19.1 µs for verification and 3.92 µs for matrix preparation. These exclude I/O, process startup, external replay and linking. [analyze.py](analyze.py) checks the [measurements](raw.csv), paired ratios and counts. The shared Windows 11 Pro host used an Intel Core i5-10210U, rustc 1.100.1, LLVM 23.1.5 and the GNU target. There is only one host.

| Unmodified file | Bytes | Scalars | SHA-256 |
| --- | ---: | ---: | --- |
| [Emoji 17](https://www.unicode.org/Public/17.0.0/emoji/emoji-test.txt) | 669326 | 623275 | `1d8a944f88d7952f7ef7c5167fef3c67995bcae24543949710231b03a201acda` |
| [W3C Japanese layout](https://www.w3.org/TR/2020/NOTE-jlreq-20200811/) | 2318308 | 1974996 | `cfb1def5bf1594d59080a26d8d03c2670bb3116490ab57ef6e131b166a7c832f` |

The reader agreed with [Python replacement decoding](https://docs.python.org/3/library/codecs.html#error-handlers) on both documents and after appending the eight adverse bytes in [cli.py](cli.py). For a local timing replay, build `driver measure.rs -o "$out/measure"`. Run `"$out/measure" emoji-test.txt layout.html > local.csv` then `python3 -IBSO analyze.py local.csv`. Check exact input hashes first. Sources can change. The program reports time for small kernels on these inputs and should not be used to rank languages.
