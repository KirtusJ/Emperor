# Typed byte counters with immutable lookup data

Use this profile for a deterministic byte counter with at most eight control states and one event per byte. A receiver chooses a transition table in FT01. The same four short native functions serve every policy in this class. Each call reads both a byte slice and a separate immutable table. The host owns both lifetimes.

[Design and transfer criteria](STUDY.md) · [Static checker](../src/packed.rs) · [Rust binding](binding.rs) · [Independent proof](https://github.com/KirtusJ/Splendida/blob/fdeefa9812a6b6262f88d3b6ce31890731db91e5/docs/packed.md) · [Validation](VALIDATION.md) · [Costs](RESULTS.md) · [Tuned Rust comparison](CONTROL.md#result) · [Source review example](whitespace/README.md) · [Optional BMI2 loop](grouped/README.md) · [Locate an event](positions/README.md) · [Additive evaluation](ADDITIVE.md)

## Table loads and host policy

The [reader binding](binding.rs) requires a checked LFENCE before the input load on every trip, including loop continuation. The [grouped binding](grouped/README.md) requires one before each length-checked block and one before each residual byte. The two receivers independently check the machine instructions, the branch targets and the table. The short files supplied for offline checks and the measurements below describe the original unfenced variants.

[An adjacent-byte observation](https://github.com/KirtusJ/Emperor/issues/4) on one virtual machine concerns memory **outside** the advertised input. The contents of the slice can be public while adjacent memory is sensitive. A valid slice, immutable policy and correct count do not address transient reads. Table addresses also reveal information about the input in ordinary execution. For sensitive data or a shared address space containing secrets, choose an independently reviewed implementation suited to the deployment. Treat an unknown processor configuration as unsupported for a confidentiality requirement.

[Intel's guidance](https://www.intel.com/content/www/us/en/developer/articles/technical/software-security-guidance/advisory-guidance/bounds-check-bypass.html) discusses placing a barrier after a bounds check. [AMD's guide](https://www.amd.com/content/dam/amd/en/documents/resources/software-techniques-for-managing-speculation.pdf) describes processor and serialization requirements. The receivers establish placement only. They cannot establish a VM's barrier semantics, isolation or constant-time behavior. No cache-channel closure has been measured.

[Current fenced timings](fenced/README.md) give the cost of the linked schedules on one processor. The grouped reader beats the single-step reader on whole inputs but loses to the bounded Rust control.

## Try a count

Use Rust with a linker on x86-64 Linux or Windows. The example shell is POSIX on Linux, run in this directory with the repositories side by side. Use a fresh checkout of [Splendida](https://github.com/KirtusJ/Splendida/tree/3a8ac9daa874eeea330b6314bc44caceccec1fe3) at `3a8ac9daa874`. These programs require no third-party crates. Python is optional for the test suite. No assembler or compiler runs while counting.

```sh
set -eu
s=../../../../../Splendida
out=$(mktemp -d)
cargo build --manifest-path ../Cargo.toml --release --locked --offline
cargo build --manifest-path "$s/Cargo.toml" --release --locked --offline --bin splendida-packed
tool="$s/target/release/splendida-packed"
type=../target/release/emperor-packed
t=../applications/utf8/scalars.ft01
"$tool" derive p32 < "$t" > "$out/rows"
"$type" p32 sysv p32-sysv.bin < "$out/rows"
"$tool" check p32 sysv "$t" p32-sysv.bin < "$out/rows"

build() { rustc --edition 2021 -O -Dwarnings -C overflow-checks=yes "$@"; }
build --crate-name emperor_fold --crate-type rlib ../src/lib.rs -o "$out/libemperor_fold.rlib"
build --crate-name splendida --crate-type rlib "$s/src/lib.rs" -o "$out/libsplendida.rlib"
program() { build -L "dependency=$out" --extern emperor_fold="$out/libemperor_fold.rlib" --extern splendida="$out/libsplendida.rlib" "$@"; }
program --crate-type rlib --crate-name emperor_linked binding.rs -o "$out/libemperor_linked.rlib"
program --extern emperor_linked="$out/libemperor_linked.rlib" reader.rs -o "$out/reader"
printf 'A\360\237\214\215' | "$out/reader" p32 "$t" "$out/rows"
```

Expect `5`, `2` and `0` separated by tabs. The five bytes contain two Unicode scalars, with no pending continuation. The [reader](reader.rs) reports input length, count and final state. A successful run exits with status 0. Treat any other status or partial output as a refusal. Substitute `p64` in both tools and use `p64-sysv.bin` for the other layout. On Windows select `windows` with the corresponding file and use binary-safe pipes. The reader always uses its platform convention and the symbols compiled into the reader. The separate type and proof commands check inert files only. They never authorize subsequent use by path.

## Static obligations

These sizes describe the inert examples. P32F and P64F, the linked forms, are three bytes longer per image. The fixed function names are private integration details. Applications must call through the binding so the exact linked bytes pass both `check_fenced` routines.

| Choice | System V | Windows x64 | Data argument | Permitted fields |
|---|---:|---:|---|---|
| P32 | [66 bytes](p32-sysv.bin) | [65 bytes](p32-windows.bin) | 256 × 4 bytes | One 4-bit code per state |
| P64 | [63 bytes](p64-sysv.bin) | [62 bytes](p64-windows.bin) | 256 × 8 bytes | Bits 3 through 6 in each byte, all other bits zero |

The selector is independent input. There is no auto-detection. [The checker](../src/packed.rs) first requires exact bytes, including the two branches. It then checks the entire data region, including reserved bits. A `Typed` object borrows the exact pair. Its transition operation requires a `State` value narrowed to 0 through 7. A table mutation can have a legal type and the wrong meaning.

The [policy verifier](https://github.com/KirtusJ/Splendida/blob/fdeefa9812a6b6262f88d3b6ce31890731db91e5/src/packed.rs) compares **every** transition in the table with the receiver's canonical FT01, including zero fields for absent states. It checks the code separately. State s always has index s. State zero starts a new stream. The caller must establish that the policy itself represents the requirement.

[TypeScript's narrowing](https://www.typescriptlang.org/docs/handbook/2/narrowing.html) is a useful comparison for selecting a profile and ruling out inconsistent operations on each branch. Dynamic policy identity needs another check. For example, one zero row and two zero rows can give identical packed bytes but permit different seeds. A private cursor accepts replacement only when the old and new FT01 bytes match exactly. Neither a report nor a loose number is an initializer. The check occurs on switching, outside the byte loop.

## What runs

The two immutable slices have no required disjointness. Each must be valid on its full extent and the table must have natural row alignment in the native binding. The four arguments are the byte pointer, a 32-bit length, seed byte and table pointer. Their registers are RDI, ESI, DL and RCX under [System V](https://gitlab.com/x86-psABIs/x86-64-ABI) and RCX, EDX, R8B and R9 on [Windows](https://learn.microsoft.com/en-us/cpp/build/x64-calling-convention). The table base moves to R11 before the originals are reused. A zero length returns the original valid seed without a data read.

The loop reads byte b, then the row at offset 4b or 8b. The row index is zero-extended before it is used in an address. Each row holds the fields for all eight states in little-endian order. The [variable shift](https://www.felixcloutier.com/x86/sal:sar:shl:shr) uses only five or six low bits of the count register. P32 scales the next count by four. P64 receives it already scaled by eight. BT extracts the selected event and ADC consumes it before the next countdown test. The final register contains count in bits 0–31 and state in bits 32–34, with higher bits clear.

Only fixed [linked functions](linked.rs) are callable from the binding. The [link checks](../LeafBindings.md) compare the call address, readable label and extent before either receiver reads the code. Linux marks these symbols hidden. Immutability, calling convention, readable executable text, valid return path, ABI-compatible host and absence of foreign mutation remain platform requirements. Do not deploy on execute-only mappings or when a control-flow policy requires a different entry sequence. See [host policy](#table-loads-and-host-policy) for restrictions even on public inputs.
