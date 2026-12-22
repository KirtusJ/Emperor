# Counting candidate mbox separators

[Task and held-out design](REQUIREMENT.md) · [Receiver policy](starts.ft01) · [Windows body](windows.bin) · [System V body](sysv.bin) · [Reader and tests](mail.rs)

The reader returns the number of lines beginning with the exact five bytes `From `, including the space. It counts a final unterminated match and can carry any partial prefix across a read. A sender and timestamp are not required. Use a [mailbox parser](https://git-scm.com/docs/git-mailsplit) for actual message extraction.

## Transfer result

The earlier [register profile](../../REGISTER.md) and [Splendida verification rules](https://github.com/KirtusJ/Splendida/tree/d76af5af876d1e7447d71d0b944a60e5afd4fa5e) accepted the two complete bodies, the six-state receiver table and a different representation of its states. No checker, profile, proof rule, Lean source, checker cap or evidence format changed. The same two proof paths were used as for the [Unicode scalar counter](../utf8/README.md). This single case selected for a finite-state interface gives no frequency estimate for arbitrary future programs.

The task was held out until the two commits named in the requirement were fixed at 15:33:08 UTC on 21 December 2026. Elapsed times below come from the work log. They include automation and concurrent activity. They are not person-hours.

| Milestone | UTC | Elapsed since opening |
| --- | --- | --- |
| Proposal read | 15:33:58 | 0 |
| First body passes type checking but fails semantic search | 15:36:06 | 2 min 08 s |
| Both corrected images through synthesis and verification | 15:36:17 | 2 min 19 s |
| Both literal claims accepted by the Lean kernel | 15:37:00 | 3 min 02 s |
| Linked reader, independent data and corrected negative test pass | 15:38:23 | 4 min 25 s |

New work includes choosing an encoding, authoring and checking byte strings, defining the receiver transitions, binding static symbols, writing an oracle and interpreting diagnostics. The table is 89 bytes. Each SF01 witness is 12 bytes. The body alone is 188 of the allowed 192 bytes. Windows has 228 bytes including its frame and System V has 230. This is close to a hard profile limit despite the modest task.

### Construction

Let e map the six progress states to `[0,3,2,5,4,7]`. Its XOR with 1 assigns labels 1,2,3,4,5,6 in order. X is the next input byte and Y is the current encoded state.

1. A bank puts the label of the required *previous* state into Z. F, r, o, m and space select 1, 2, 3, 4, 5 respectively. All other bytes select zero.
2. Replace Y with Y XOR 1. A comparison produces a full byte mask on equality with Z and zero otherwise. Mask Y. Now a matching byte leaves its label and a mismatch leaves zero. No byte selects label 6. Only result 5 emits.
3. Substitute Y through the low nibbles of `00745237`, least significant first. Indices 0 and 5 both select remainder 7. Indices 1 through 4 select 3, 2, 5 and 4.
4. Finally mask the result to zero on LF. This reset works from every state, including the remainder and any failed partial prefix.

The bank uses six ordered thresholds. Two isolated bytes need start and stop thresholds. The others share a narrow region where low nibbles are distinct.

| Cut in hex | Packed u64 in hex | Domain until next cut |
| --- | --- | --- |
| 20 | `0000000000000005` | space |
| 21 | `0000000000000000` | unused |
| 46 | `0000000001000000` | F |
| 47 | `0000000000000000` | unused |
| 6D | `3040000000000200` | m through r |
| 73 | `0000000000000000` | remainder of the byte range |

A mismatch cannot restart the prefix until LF. This is the distinction between `note\nFro` and `not\neFro` when both are followed by `m sender`. By induction, the logical state is the exact length of the matched prefix at the line start, or 5 if the line has already succeeded or failed. The fifth byte is the only counting edge.

### A failed encoding

An early word `00742537` swapped two nibbles. This passed the type system. The inert model incorrectly counts `Frm `. With the intended map, the first disagreement occurs in abstract state 1 on r. Search initially permits a different representation for the state after Fr. It then fails at state 2 on m. The regression restores the wrong byte **only in a data buffer** and checks both diagnostics. Its initial expectation treated the two diagnostics as identical and failed. Static binding tests never invoked the erroneous function.

## Reproduce

Run from this directory with x86-64 Rust, a POSIX shell, Python 3 and a sibling checkout of the [pinned Splendida tree](https://github.com/KirtusJ/Splendida/tree/d76af5af876d1e7447d71d0b944a60e5afd4fa5e). On Windows use byte-preserving pipes and the corresponding executable names. The desktop program needs only the linked application and Rust libraries at build time. Review both fixtures before building. The application checks the [linked text](../../LeafBindings.md) and replays each chunk through Splendida while calling a fixed local function. It never maps supplied files as code at runtime.

```sh
set -eu
sf=../../../../../../Splendida
out=$(mktemp -d)
build() { rustc --edition 2021 -O -Dwarnings -C overflow-checks=yes -C strip=none "$@"; }
build --crate-name emperor_fold --crate-type rlib ../../src/lib.rs -o "$out/libemperor_fold.rlib"
build --crate-name splendida --crate-type rlib "$sf/src/lib.rs" -o "$out/libsplendida.rlib"
reader() { build --extern emperor_fold="$out/libemperor_fold.rlib" --extern splendida="$out/libsplendida.rlib" mail.rs "$@"; }
reader --test -o "$out/suite"
reader -o "$out/mail"
"$out/suite"
printf 'From candidate\n>From body\n' | "$out/mail"
python3 -IBSO audit.py --reader "$out/mail" --grep "$(command -v grep)"
```

Use GNU grep for the comparison. Optional positional paths after the reader and grep add archive data. [audit.py](audit.py) can check both unstripped local Windows GNU builds first via `--pe program.exe tests.exe`. The test suite compares all 1,536 one-byte transitions with a separately written prefix rule, checks every division of eight directed inputs into three possibly empty pieces with every assignment of ABIs, and reads a long stream across buffer boundaries. Both linked Windows GNU executables contained the exact two fixed symbols.

For independent offline replay with the optional Lean toolchain, continue from the same directory. Both programs must exit successfully. Here the System V kernel receipt is 340 bytes and Windows 338, including the complete input payload and 9-byte header. See the [meaning of receipts](https://github.com/KirtusJ/Splendida/blob/d76af5af876d1e7447d71d0b944a60e5afd4fa5e/docs/register.md).

```sh
d="$PWD"
cd "$sf"
cargo build --offline --locked --release
lake_dir="$PWD/proof/lean"
(cd "$lake_dir" && lake build Splendida.RegisterProof Splendida.Observation)
for a in windows sysv; do
  target/release/splendida-fold prove er01 "$a" "$d/starts.ft01" "$d/$a.bin" > "$out/$a.map"
  cmp "$out/$a.map" "$d/$a.sf01"
  target/release/splendida-fold check er01 "$a" "$d/starts.ft01" "$d/$a.bin" < "$out/$a.map"
  (cd "$lake_dir" && lake env lean -s 64000 --run FoldReplay.lean er01 "$a" "$d/starts.ft01" "$d/$a.bin" < "$out/$a.map" > "$out/$a.sv01")
done
```

The kernel proves the decoded-model claim. Matching the intended line convention to the table, the correspondence to real instructions, return and readable-range obligations and the loader remain separate.

## External controls

On Windows 11, Rust 1.100.1 with the GNU target, GNU grep 3.0 in C locale and Python's LF-split oracle agreed with the reader on 22 local cases and these three unmodified [Git 2.47.0 mail fixtures](https://github.com/git/git/tree/v2.47.0/t/t5100). This comparison uses line prefixes only. It makes no claim about the Git message parser.

| File | Bytes | Candidates | SHA-256 |
| --- | ---: | ---: | --- |
| [sample.mbox](https://raw.githubusercontent.com/git/git/v2.47.0/t/t5100/sample.mbox) | 20861 | 18 | `c1b7fc338ed7f0f3dbf6de5108f80355f3966f41cc88b6b169c25ae9185db1bc` |
| [rfc2047-samples.mbox](https://raw.githubusercontent.com/git/git/v2.47.0/t/t5100/rfc2047-samples.mbox) | 1630 | 11 | `8d79a4502e3072e0216769edc2b3036aadb501061c5f712f26a90f110b3e8714` |
| [sample.mboxrd](https://raw.githubusercontent.com/git/git/v2.47.0/t/t5100/sample.mboxrd) | 562 | 3 | `a548a2ff4a0f8739d7bff9700d8a5ea3a892a267278ab646be6de230a62f9ea1` |
