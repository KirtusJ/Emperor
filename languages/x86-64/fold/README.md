# Typed byte-slice programs

[Replace a running implementation](live/README.md) · [Compare revision costs with Rust and C](live/bench/README.md)

[Generate an ER01 program](synthesis/README.md) · [Measure alternatives](synthesis/Measurements.md) · [Wire checked operations together](circuit/README.md) · [Bind the actual function](LeafBindings.md)

A program reads one immutable byte at a time, carries a byte of state and counts events. For the variable-body profiles the function body is its source. [EF01](SPEC.md) is a static, target-specific profile of Emperor. It admits different straight-line bodies inside one checked traversal. The [cost study](STUDY.md) specifies how to assess reuse. The [comparative results](COST.md) include failed attempts, case timings and a Rust control.

## Selecting the profile

[ER01](REGISTER.md) keeps the same call and result types, adds three operations on packed register constants and uses a separate loop envelope. It requires explicit selection. The [Unicode scalar counter](applications/utf8/README.md) includes a desktop reader and a measured comparison with Rust. A [mail inventory reader](applications/mbox/README.md) uses the same profile and verifier for an independently selected task. The [JSON reader](applications/members/README.md) includes a structural member-count theorem and [paired replay measurements](applications/members/STUDY.md). The separate [block experiment](applications/members/Blocks.md) asks when the same program can consume less input. The [frame candidate reader](applications/frames/README.md) uses ten control states with an independently checkable lower bound. Its [diagnostic mode](applications/frames/detail/README.md) can restore a 12-state reader when all possible destinations agree. The [paired experiments](applications/frames/detail/SCHEDULES.md) compare alternative instruction sequences and four Rust baselines.

[EW01](scatter/README.md) composes a typed EF01 body with a count pass and a bounded output pass. It can write ordered event offsets into a disjoint buffer. [Short capacity](scatter/Layout.md) has a separate result and leaves that call’s destination unchanged.

For [P32 and P64](packed/README.md), the FT01 policy supplies the behavior. An untrusted generator derives a layout for a fixed loop. The binding checks both the code and the table passed as a fourth argument. Each layout fixes the loop, restricts the carry to three bits and changes the authorized reads. The [reader](packed/reader.rs) checks the policy and the actual linked bytes before processing input. [GB01](packed/grouped/README.md) reuses a P64 claim for an optional BMI2 loop with explicit CPU detection. Current linked readers require P32F, P64F or GB01F with the [load fences and host conditions](packed/README.md#table-loads-and-host-policy). Earlier timings describe the original, unfenced instructions.

The [additive evaluator](packed/ADDITIVE.md) checks when the final state and event count can be recovered from independent byte weights. The alternative host path requires an explicit result-only contract.

## Try a file

The Rust tools need no third-party crates. Use the commands below from this directory in a POSIX shell. Use a byte-preserving redirect when running the command elsewhere. The scanner accepts a raw file on standard input. It never runs those bytes.

```sh
cargo build --release --locked --offline
cargo test --locked --offline
target/release/emperor-fold explain sysv < examples/pair-sysv.bin
target/release/emperor-fold check sysv < examples/pair-sysv.bin > accepted.bin &&
  cmp examples/pair-sysv.bin accepted.bin
```

Choose `sysv` or `windows` explicitly. The `explain` table gives byte offsets, rule sizes, types of R8, R10 and R11 after each rule and whether the event has been emitted. The emission flag records use of an instruction, regardless of the value of the bit. A comparison and SET count as a single rule. The five rules in the pair example occupy 25 bytes. The entire System V function occupies 65 bytes. Windows needs 60.

`check` returns 0 with an exact echo on success. Status 2 rejects the file and reports the failing offset and rule on standard error. Status 3 covers usage, binary terminal streams and caught I/O errors. Require successful completion and exact output. Treat all other outcomes as no decision. The binary process reads at most 155 bytes, including the extra byte used to detect oversize input. Use files or a supervised transport with a deadline. The library in [src/lib.rs](src/lib.rs) operates directly on a borrowed slice without allocation.

## Why a type check is useful and insufficient

In [pair](examples/pair-sysv.bin), the state encodes whether the preceding byte was a carriage return (13). The body compares the new byte to line feed (10), intersects that bit with the state and emits it. The state then becomes one if the current byte is 13 and zero otherwise. [Mask](examples/mask-sysv.bin) uses a different calculation and 255 for true. Both satisfy the same abstract transition table when called with the appropriate state representation.

[Lost carry](examples/lost-carry-sysv.bin) passes the type check. With prior state 1 and byte 13 it emits the correct zero but clears the state. On `0D 0D 0A` it misses a pair. [Splendida](https://github.com/KirtusJ/Splendida) can check the transition contract including the successor. Its finite representation witness is a separate obligation. A type judgement alone cannot supply the protocol's meaning, a trustworthy call site or loader isolation.

## Call one known function

The [stream counter](desktop/lines.rs) reads standard input and prints the number of adjacent CR LF pairs. It does no text conversion on redirected binary input. It links the **fixed pair example** into its executable at build time. It never loads a function from a path. Inspect the [binding](desktop/counter.rs) and the [ABI assumptions](SPEC.md) before use. The leaf is an ordinary direct C-ABI callee for x86-64 Linux and Windows, with separate literal instruction bytes for each. The checker itself contains no unsafe Rust.

```sh
rustc --edition=2021 -O -Dwarnings -C overflow-checks=yes --test desktop/lines.rs -o target/test-lines
target/test-lines
rustc --edition=2021 -O -Dwarnings -C overflow-checks=yes desktop/lines.rs -o target/lines
printf 'first\r\nsecond\r\n' | target/lines
python3 -IBSO tests/commands.py target/release/emperor-fold target/lines
```

The Rust wrapper caps each call at `u32::MAX`. The ABI reserves exactly 32 bits of the return word for the count. A byte can contribute one event. An unrestricted 64-bit length would invalidate that bound. The consumer carries state between calls and rejects overflow of its running 64-bit total before updating the stored phase. Its cheap checks on the returned word cannot detect every wrong count.

The [interchangeable stream reader](applications/blocks/specialization/STREAM.md) checks each chunk, translates its carry, and switches among four linked functions.

## Evidence

[Compare the two Rust receivers](TESTING.md) or [replay a representation in Lean](https://github.com/KirtusJ/Splendida/blob/01aaf9d28d2a977274122fa7701cdd4b26b977e3/proof/lean/Streaming.md).

* [Typing tests](tests/typing.rs) check the static judgements, both ABI boundaries, every pair of byte operands under six unsigned comparisons and both comparison forms, the largest body, scratch initialization and emission. The two encodings are compared with a reference over all 256 seeds and all 256 next bytes. The application promises meaning only for the chosen representatives.
* [Machine tests](tests/machine.py) use Capstone 5.0.7 and Unicorn 2.1.4 with Python 3.11 or later. Run `python3 -BO tests/machine.py`. The six reviewed literals must match the files exactly. Across 3,960 modeled executions the checks cover data-read order and size, absence of writes, preserved registers, stack balance, return target, both page edges, high argument bits and zero length. These are observations of an emulator.
* The native consumer tests every ordered byte pair split across two calls and tests the arithmetic of a split above 4 GiB without allocating that input. [Command tests](tests/commands.py) cover eight binary streams and check that the expected literal occurs in the executable. Presence alone does not establish the path of execution.

EF01 does not authorize installation of a submitted function. Code review, an immutable binding, memory lifetime, ABI compliance and platform policy are still the responsibility of the caller.
