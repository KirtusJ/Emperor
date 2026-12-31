# Emperor x86-64 · Unsigned thresholds

This first binary assembly profile accepts a **complete native instruction stream as source**. An editor supplies bytes directly. There is no textual program, intermediate bytecode, translation or runtime interpreter between that buffer and the bytes under review. The example is a raw function body. It is not an executable file.

[Both argument conventions](two-abi/README.md) · [Typed byte-slice traversal](fold/README.md) · [Writing event offsets](fold/scatter/README.md) · [Programs in cells](cells/README.md) · [Binary example](borrow.bin) · [Desktop binding](../../bindings/rust/README.md) · [Splendida](https://github.com/KirtusJ/Splendida) · [Checks](check.rs) · [Arithmetic](Threshold.lean)

## SP01 contract

For every 32-bit unsigned input `x` in EDI, the whole RAX result must be exactly 1 when `x ≤ k` and 0 otherwise. The receiver chooses the unsigned 32-bit limit `k`. Entry follows the [System V AMD64](https://gitlab.com/x86-psABIs/x86-64-ABI) integer convention. Assume arbitrary incoming RAX, upper RDI and arithmetic flags, valid instruction fetch and a normal near return in 64-bit mode. Preserve all other general registers and memory apart from the ordinary advance of RSP by eight. Control returns to the address read from the original stack top. Arithmetic flags are unspecified on return.

No mode prefixes, labels, indirect body transfers, additional instructions, padding, relocations or trailing bytes are permitted. This exercise does not cover faults, asynchronous events, loader policy, memory permissions, unwind data or indirect branch protection.

## Complete grammar

Hex in this table is explanatory. Only literal bytes are source. `C` stands for exactly one comparison sequence in the second table. Choose one entire row.

| Complete bytes | Predicate | Lengths |
|---|---|---|
| `31 C0` · C · `0F 92 C0 C3` | x < c | 9 or 12 |
| `31 C0` · C · `0F 96 C0 C3` | x ≤ c | 9 or 12 |
| C · `19 C0 F7 D8 C3` | x < c | 8 or 11 |

| Comparison bytes | Unsigned constant c |
|---|---|
| `83 FF b` | Sign-extend the byte b to 32 bits, then interpret as unsigned |
| `81 FF a b c d` | Four bytes in little-endian order |

The two long forms that begin with XOR clear EAX before setting AL. The third form subtracts EAX from itself with borrow and negates the difference. The same unknown register value occurs on both sides of the subtraction. With borrow 1, this computes −1 then 1 modulo 2³². With borrow 0 it gives 0. These 32-bit operations clear the upper half of RAX. See [Intel's manual](https://www.intel.com/content/www/us/en/developer/articles/technical/intel-sdm.html) for the instruction definitions. The second legal SBB encoding `1B C0` lies outside this deliberately literal grammar.

The first two columns of [the fixed reference trial](../../native/README.md) require exact spellings. This profile instead checks the predicate within its grammar. [The eight source bytes](borrow.bin) `83 FF 0B 19 C0 F7 D8 C3` meet the requirement for 10 but match neither previous reference. They refute a proposed nine-byte minimum. We have no proof that eight is minimal outside this grammar.

## Checking the source

From this directory, the following checks the binary with a local reference tool. The decimal command argument is a receiver setting. The program never goes through a text assembler.

```sh
rustc --edition 2021 -O check.rs -o check
./check 10 < borrow.bin
```

Status 0 means a match. Status 1 means no match. Status 2 signals input or usage trouble. Require EOF on a bounded, trusted input stream. No executing or loading function is provided. For binary-only communication and concrete failure witnesses use [SP01](../../bindings/rust/README.md).

## Why a separate language experiment?

For any fixed bound at most six strings are permitted. A receiver can simply generate and compare those references. With `N = 2^32`, each constant has one full-width encoding and the 256 sign-extendible constants have a second one. For the inclusive form there are N + 256 strings. Each strict form excludes both encodings of 0, leaving N + 254. Across every representable goal there are **12,884,902,652** matching strings in all. No global table is needed.

At k = 127 the inclusive constant has two widths but 128 has one. At k = 4,294,967,295 only the two inclusive encodings work. A checker that increments that bound in 32 bits would admit an always-false function. [Splendida](https://github.com/KirtusJ/Splendida) constructs alternatives and also checks their meaning. A counterexample can help the editor repair a wrong boundary. These uses justify a measurable experiment. There is no general performance or productivity claim.

## Two calling conventions

The [separate receiver experiment](two-abi/README.md) adds a caller-selected Windows x64 rule and distinguishes wrong-register use from a numerical mismatch. It does not change the System V checker in this directory.

## Independent checks

- Run `python3 -IBSO replay.py` with GNU binutils, GCC and Rust or add `--llvm` with Clang and rust-objcopy. The Rust tests compared 65 reference instances across 15 bounds with 176,715 one-byte substitutions and 16,640 extensions. [GNU replay](https://github.com/KirtusJ/emperor-x86-64/actions/runs/50752823030). These runs never call submitted functions.
- The assembly [control](borrow.s) reproduces the eight bytes. Clang 15.0.1 with `-Os`, `-Oz` and `-O3` produced nine bytes for [the C control](reference.c) on the Linux target. One byte saved says nothing about latency. On the Windows target the comparison instead reads ECX. COFF requires extracting the section explicitly with the tested LLVM tools.
- Run `python3 -BO emulate.py` with Unicorn 2.1.4 and Capstone 5.0.7. The script constructs its own controls, without reading source files. It checked 32,768 modeled executions, including the alternate SBB. Each checks all 14 general registers other than RAX and RSP against the initial values. RSP and the return target are checked separately. Fourteen controls give the right predicate while changing one preserved register apiece. With EDI = 11 and ECX = 10 the System V and [Windows](https://learn.microsoft.com/en-us/cpp/build/x64-calling-convention) encodings returned 0 and 1 respectively. Reversing these register values reversed the results. Never treat acceptance as a Windows calling convention check.
- [Processor controls](processor.md) exercise fixed local instruction sequences on an x86-64 CPU. They add a different failure mode from that of matching two software models.
- Run `lean Threshold.lean` with Lean 4.19.0 for the arithmetic after decoding. The negative short-immediate cases use kernel reduction. The file prints the axioms of its main declarations. See the optional [byte-level model](https://github.com/KirtusJ/Splendida/tree/dc0a15c1a721e08f1dbb5d385bc736f881c5adf5/proof/lean) for the additional parser, return and whole-request claims.

The [initial experiment](https://github.com/KirtusJ/emperor-x86-64/tree/49a53a44139ea095b9eef80cea7e8230bb079d83/experiments/threshold) remains a historical reference. All eight transferred files were identical at [import](https://github.com/KirtusJ/Emperor/commit/0705eb5936472621e9ef10c8ec82f62cc390badb). This directory is the maintained language source.
