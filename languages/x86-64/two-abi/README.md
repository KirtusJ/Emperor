# An unsigned predicate under two x86-64 calling conventions

This experiment asks whether a recipient can check the entire body of a small native function against an independently specified requirement. The recipient chooses both the argument register and the limit. The [compiler census and pair comparison](census/README.md) cover 432 unsigned cases and 24 signed controls. The [processor study](processor/README.md) covers 27 fixed bodies, including correct numerical results paired with unintended register and memory changes. The [plan](PLAN.md) separates these tests from emulation.

[Specification](SPEC.md) · [Encodings](shapes.txt) · [Recognizer](recognize.rs) · [Controls](controls.tsv) · [Companion proof rule](https://github.com/KirtusJ/Splendida/blob/6c30a24da389e5b0eed995f6f697e4f60953debb/docs/threshold.md)

## What the receiver can say

For a limit of 10, the bytes `83 ff 0b 19 c0 f7 d8 c3` satisfy the System V requirement. The comparison uses the low 32 bits of RDI. Substituting F9h for FFh changes the argument register to ECX and satisfies the Windows x64 requirement instead. Keeping the first body but changing the requested limit to 11 yields a least counterexample at input 11. It returns 0 when the recipient expects 1.

The [core recognizer](recognize.rs) has no loader. Its result distinguishes an unsupported encoding, the other argument convention, a predicate mismatch and acceptance. An unsupported result carries no behavioral conclusion. A structural convention mismatch need not imply any arithmetic disagreement for a constant function. This profile is separate from the [System V interface](../README.md).

## Results on the fixed examples

Eighteen byte strings, each read under both conventions, have 36 prior semantic judgments. Column labels refer to the whole contract, including non-result registers and the normal return.

| Prior judgment | Accepted | Outside | Other convention | Arithmetic mismatch |
|---|---:|---:|---:|---:|
| Meets contract | 8 | 2 | 0 | 0 |
| Violates contract | 0 | 16 | 9 | 1 |

- **W09 and W10** are valid alternatives outside the profile under System V and Windows respectively. W09 masks the borrow to one bit. W10 compares 10 against ECX in the reverse order and overwrites the low byte of 10, whose higher bits were all zero.
- **W11** on System V returns false at the inclusive boundary of 10. The recognizer reports exactly that input.
- **W16, W17 and W18** give the expected value under Windows, System V and System V respectively. They also change RDX, advance RSP by an extra eight bytes or clear the upper half of RDI. Testing only the returned number misses those violations.

[Emulation](emulate.py) exercised 1,296 initial states per body across register values, argument high halves, accumulator contents and flags. Both conventions were scored on each of the 23,328 calls. The observed failure sets agreed with all 36 judgments. The monitor records the full output and other general registers, next instruction address, stack position, data accesses and stack contents. Two constant controls added 2,592 calls with no difference in results between the conventions. A finite sample can expose an incorrect implementation. It cannot establish correctness on every input.

## Static comparison

[The audit](audit.rs) constructs reference byte sets from a limit, compares every System V decision for acceptance against the original recognizer, and can compare all four outcomes against Splendida. One run with the companion and a second without it gave the same counts on the same cases. They are two paths through one experiment.

| Measurement | Count |
|---|---:|
| Inclusive limits, each tested under both conventions | 267 |
| Matching sources, both conventions together | 3,130 |
| Receiver queries, including repeated inputs | 9,836,750 |
| One-byte substitutions | 8,160,510 |
| Substitutions preserving an already accepted source at its limit | 0 |
| Substitutions repairing an empty strict cutoff at limit zero | 12 |

The substitutions cover every alternative byte at each offset. The count includes eight strict encodings of the empty predicate, four per convention, which no inclusive policy can accept. A substitution can repair such a source. For example, changing the strict operand from 0 to 1 satisfies the limit zero. The audit also checks all proper truncations of these examples and all one-byte prefixes and suffixes. The queries reuse the same rules and are neither independent trials nor a sample from deployed code.

## Reproduce

Run from this directory using Rust 2021 edition. These shell commands build test programs in a fresh directory. Nothing supplied to the recognizer is executed.

```sh
set -eu
work=$(mktemp -d)
rustc --edition 2021 -O -D warnings audit.rs -o "$work/audit"
"$work/audit"
```

For the cross-check, use [this Splendida source revision](https://github.com/KirtusJ/Splendida/tree/6c30a24da389e5b0eed995f6f697e4f60953debb). Set `SPLENDIDA` to the absolute path of that checkout. Use the same Rust toolchain for both commands, in the same shell as above.

```sh
rustc --edition 2021 -O -D warnings -C overflow-checks=yes \
  --crate-type rlib --crate-name splendida "$SPLENDIDA/src/lib.rs" \
  -o "$work/libsplendida.rlib"
rustc --edition 2021 -O -D warnings --cfg companion \
  --extern "splendida=$work/libsplendida.rlib" audit.rs -o "$work/paired"
"$work/paired"
```

The optional emulator uses the [Capstone](https://www.capstone-engine.org/) and [Unicorn](https://www.unicorn-engine.org/) Python bindings. Run `python3 -BO emulate.py` in an environment with both installed. The script runs hand-listed controls in a virtual processor and compares against the TSV table. It accepts no program path. The reported run used Rust 1.100.1, Python 3.14.7, Unicorn 2.1.4 and Capstone package 5.0.9 on x86-64 Windows.

These tests give no authority to execute bytes. Shared encodings, model choices, toolchain assumptions and a common host limit independence. No measurement here establishes general compiler coverage, processor equivalence, performance or deployment safety.
