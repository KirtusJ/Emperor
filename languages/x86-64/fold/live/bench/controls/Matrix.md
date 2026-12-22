# First-fault scanner controls

The [Rust worker](matrix.rs) and [C worker](matrix.c) each support two builds. An unchanged binary accepts successive proposed transition matrices. A fixed build uses one matrix compiled into the scanner. All four workers require an accepted configuration before scanning. The worker reads binary data only. It has no compiler, code loader or policy file interface.

## Commands

Use one command at a time. All fields are unsigned, with no padding or line endings. Read the flushed reply before sending the next command.

| Command | Request | Reply |
| --- | --- | --- |
| Configure | byte 1, 16 requirement bytes, 16 proposal bytes | byte 0 on acceptance or 1 on refusal |
| Scan | byte 2, initial state byte, four-byte little-endian length, payload | four-byte little-endian event count, final state byte |

Each matrix has four rows and four columns. Entry `4 * state + byte` is the next state for states and bytes 0 through 3. Every entry must be in 0 through 4. Any other input byte enters state 4. Entry into 4 emits one event. State 4 stays in 4 and emits nothing, even on additional invalid bytes. An empty scan returns zero and the supplied state.

A scan accepts initial states 0 through 4 and at most 1,048,576 bytes. The complete payload is read before scanning. The scanner may stop at the first fault since no suffix can change either output. To continue under one policy, supply the preceding final state and sum counts. Each scan carries its own initial state.

A refusal keeps the previous configuration intact. Before the first acceptance, a refusal leaves scanning unavailable. EOF between commands ends cleanly. A short command, unknown command, scan before admission, invalid initial state or oversized length ends the worker with nonzero status and no reply to that command.

## Admission and comparison

Both workers check the range of both matrices. Fixed workers also require the proposal to equal the compiled literals. For each eligible proposal the source enumerates all five states and 256 input bytes. It calls the candidate scanner on a one-byte slice and compares the event **and** next state to the independently supplied requirement. Only a successful comparison replaces the active configuration. Optimizers may simplify checks, especially for cases whose result is independent of the matrix.

The precompiled worker uses 1,024 entries holding next-row offsets. The fixed worker uses one 64-bit word, with four bits per transition. Both are ordinary trusted programs. The precompiled control tests whether a matrix revision can be handled cheaply as data. Building new code is an extra cost of the fixed comparison. Passing two identical bad policies cannot establish their intended meaning. The caller is responsible for obtaining an independent requirement. This check neither verifies arbitrary native code nor measures how an author arrived at a revision.

## Build and check

Use the [pair control build flags](README.md#build-and-check) with `matrix.rs` and `matrix.c`. For a fixed build, replace the single marker `b"/*MATRIX*/ 255"` in the original source with `b", ".join(str(x).encode("ascii") for x in table)` for exactly 16 integer entries in 0 through 4. The [test helper](matrix_check.py) checks that contract before substitution. Compile the resulting source with the same flags.

Run `python3 -IB matrix_check.py` from this directory with `rustc` and `cc` on the search path. The Windows compiler arguments are identical to the ones for `check.py` in the pair guide. The script prints the temporary directory where it leaves its four source copies and executables.

The check uses a separate Python transition loop that processes the entire input even after a fault. It exercises every one-byte case on the test matrices, splits a longer input at each boundary, checks maximum lengths and attempts a scan after each rejected edit. It changes every matrix cell in turn, tries out-of-range entries and checks that a different valid policy succeeds only in the parameterized build. Malformed commands use separate processes. These finite tests cover selected matrices and one-byte transitions, with no claim of exhaustive coverage of all matrices or streams.
