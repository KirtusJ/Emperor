# GB01 · Grouped P64 transitions

[Design and criteria](../GROUPS.md) · [Encoding and static types](../../src/grouped.rs) · [Splendida proof](https://github.com/KirtusJ/Splendida/blob/6441bcfa420d5efbfc71664ca4caaa559f46da3e/docs/grouped.md) · [Measurement tables](RESULTS.md) · [Fixed receiver](accelerated.rs)

The [linked images](images.rs) use GB01F. Two additional LFENCE instructions increase the code size by six bytes. The main branch target is the fence guarding a complete group. The residual branch target is the fence guarding one byte. The width proof still covers each load in its group. The [host restrictions](../README.md#table-loads-and-host-policy) apply even to a public input. The offline commands and original measurements use GB01. The binding accepts only the fenced schedule.

GB01 is optional. It uses BMI2 to process several consecutive bytes per loop iteration. Use it when the receiver has both a policy-specific P64 claim and a reason to keep independently checkable machine instructions. On the measured host, tuned safe Rust processed the same buffers faster.

## Build and inspect

Start in the [parent directory](../README.md#try-a-count). Use a fresh temporary output directory, the pinned Splendida commit `3a8ac9daa874` and the build commands through the reader. The paths below assume Linux x86-64. Use binary pipes, select `windows` on Windows, and check every exit code. No output file is executed.

```sh
cargo build --manifest-path "$s/Cargo.toml" --offline --release --locked --bin splendida-grouped
g=../target/release/emperor-grouped
sg="$s/target/release/splendida-grouped"
"$tool" derive p64 < "$t" > "$out/rows64"
"$g" emit sysv 4 > "$out/four.bin"
"$g" check sysv 4 "$out/four.bin" < "$out/rows64"
"$sg" sysv 4 "$t" "$out/four.bin" < "$out/rows64"
python3 -IBSO grouped/processes.py "$g" "$sg" "$s/examples/grouped"
```

The emitter writes the exact instruction stream. Check expects 2,048 bytes on stdin, a regular file of at most 228 instruction bytes, an explicit ABI and a single digit 2 through 8. A structural success means the image and table have the selected shape. The last check includes all the expected state transitions. Both checkers return 0 on success, 2 on refusal and 3 on invocation or I/O error. Fail closed on any problem. Acceptance is about one snapshot. Path names do not preserve identity.

## What the types allow

| Input | Result | Remaining obligation |
|---|---|---|
| Integer 2…8 | `Block` | Select an ABI explicitly |
| Canonical bytes and row format | `grouped::Typed` | Check the FT01 meaning |
| Accepted P64 claim and grouped program for the same ABI | `splendida::grouped::Checked` | Establish CPU support and the linked target |
| Runtime CPU detection, original binding and fixed four-step symbol | `Accelerated` | Keep platform and memory premises true |
| A private cursor and one byte slice | `Report` | Use it as an observation, never as a seed |

The [binding](accelerated.rs) only exposes k = 4 for execution. Other widths are available as inert files and fixed functions in test builds. The format and proof are valid even on a machine that cannot run BMI2. A call cannot pass a Boolean in place of `Bmi2`, create its private fields or move it safely between threads. Maximal portability requires the baseline compiler target. [Rust's detector](https://doc.rust-lang.org/std/macro.is_x86_feature_detected.html) may reuse the platform feature result. The type alone cannot protect against migration to an incompatible processor or a VM silently changing its CPU contract. If the process lacks a homogeneous stable baseline, keep the original binding. Detection is explicit. There is no silent change of instructions on refusal.

```rust
let cpu = emperor_grouped::Bmi2::detect().ok_or("BMI2 unavailable")?;
let fast = emperor_grouped::Accelerated::four(cpu, original_p64)
    .map_err(|_| "transfer refused")?;
let mut cursor = fast.start();
let first = cursor.push(bytes).map_err(|_| "read refused")?;
```

A linked function and its byte alias must have identical addresses in readable, immutable text. The program cannot be selected by a raw pointer or by a file at run time. A privileged loader, ABI error, foreign mutation, unstable CPU features, or a platform requiring a different indirect-branch entry invalidates the assumptions. The table lookup can reveal the input through its addresses.

## Instruction layout

For an entry length E of 10 on Windows or 11 on System V the file has E+73+18k bytes. The two long branch displacements are +(18k+16) and −(18k+16). Each 18-byte lane loads byte j through R9 into R8D with zero extension. SHRX reads a 64-bit word at R11+8×R8 and shifts it by RCX modulo 64. A BT on bit 6 supplies the carry consumed by ADC. A count cannot overflow with a 32-bit input length and at most one increment per byte. No mask can repair an invalid row. Instead the type requires bits 0, 1, 2 and 7 of every byte to be zero.

After k consecutive transitions, R9 advances by k and EDX decreases by k. The unsigned comparison permits this only for complete blocks. A residual loop of one lane handles remaining bytes. Its two short branches skip or repeat exactly 25 bytes. Zero length jumps to the return path without a data read. The shift by three and mask by seven recover the final state. RAX contains the count in bits 0…31 and state in bits 32…34.

Splendida's [block proof](https://github.com/KirtusJ/Splendida/blob/6441bcfa420d5efbfc71664ca4caaa559f46da3e/proof/lean/Splendida/Grouped.lean) equates grouped and one-byte positions, including traces. The [transfer theorem](https://github.com/KirtusJ/Splendida/blob/6441bcfa420d5efbfc71664ca4caaa559f46da3e/proof/lean/Splendida/GroupedProof.lean) preserves a claim about identical policy and data. It assumes the stated instruction effects. The mapping to x86 and the correspondence between the Rust and Lean implementations remain separate obligations.

## Tests

Run from the same parent shell with a generic baseline build. The [fixed symbols](images.rs) use numeric byte directives. The [type cases](type_cases.py) check one positive compilation and four particular compiler refusals. The platform tests report explicitly if BMI2 is unavailable. The optional emulator uses Capstone 5.0.7 and Unicorn 2.1.4.

```sh
gbuild() { program --extern emperor_linked="$out/libemperor_linked.rlib" "$@"; }
gbuild --test grouped/accelerated.rs -o "$out/group-tests"
"$out/group-tests" --nocapture
gbuild --crate-name emperor_grouped --crate-type rlib grouped/accelerated.rs -o "$out/libemperor_grouped.rlib"
python3 -IBSO grouped/type_cases.py "$out"
python3 -IBSO grouped/results.py
python3 -BO grouped/processor.py "$s/examples/grouped"
```

Both ABIs and all seven widths matched the linked text. The [native tests](tests.rs) passed 143,360 lane trials on one supporting Intel i5-10210U and 1,400 streaming checkpoints. The lane fixture uses a maximal 6,149-byte policy where a zero input preserves the state. It exercises every starting state and byte at every position. That maximum exceeds the optional literal policy replay driver's limit. The independent [emulator](processor.py) matched 7,728 ordered read traces, including zero lengths, short blocks, input and table addresses above 4 GiB and a read-only alias. The first harness incorrectly identified the exit by counting six instructions from the end. It failed at disassembly. The corrected test resolves the target to the final SHR and reruns every case.

## Measured cost

[Protocol fixed before timing](https://github.com/KirtusJ/Emperor/blob/0c870afb7b9199e1790a28499d4d797d6ef6afbf/languages/x86-64/fold/packed/GROUPS.md) · [All 1,504 observations](timings.csv) · [Summaries](RESULTS.md)

For the four-step Windows path the paired median whole-buffer time ratios were 0.632–0.642 relative to the scalar P64 leaf. It won all 80 such pairs. Against host-tuned safe Rust with the same arithmetic bound, the ratios were 1.072–1.091. GB01 won only 5 of 80 pairs, meeting neither threshold on any input. The linked code grew from 62 to 155 bytes for this ABI. The timing binary's linked Windows leaf bytes matched the P64, GB01 and ER01 fixtures. The recorded CSV has SHA-256 `b1cbdbfb512eba2301f20ef7920fe798e9f0384f82d20d03e7dce5248c25d150`. No inference about other group sizes or CPUs follows.

Checking the full grouped claim took 13.16 µs per operation. Transferring existing semantic evidence took 148 ns. Preparing the actual linked grouped binding from an existing P64 binding took 814 ns, including the structural data check. **The original binding itself cost 13.43 µs.** A new application still pays for its policy, data and original acceptance. Transfer is useful for reuse. These are in-process medians of batches. They exclude code generation, optional kernel replay, I/O, startup, CPU detection and loading.

To repeat on a compatible processor, rebuild **all libraries** from scratch with `-C target-cpu=native` added to the build function. Use the [same five input files](../RESULTS.md#repeat). Keep the native products local to that host. Run the following from the parent directory after that build.

```sh
gbuild --extern emperor_grouped="$out/libemperor_grouped.rlib" --cfg bounded --cfg gb01 measure.rs -o "$out/group-time"
"$out/group-time" --check "$out/inputs"
"$out/group-time" --time "$out/inputs" > "$out/group.csv"
python3 -IBSO grouped/results.py --fenced "$out/group.csv" > "$out/group.md"
```

The current run uses Rust 64, P64F, GB01F and ER01. Use `python3 -IBSO grouped/results.py` without arguments for the historical P64 and GB01 data. The [script](results.py) also validates the separately recorded bulk and setup rows. Interpret the same-host timings under the [original limitations](../RESULTS.md#evidence-and-alternative-explanations).
