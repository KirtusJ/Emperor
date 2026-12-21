# Counting completed frame candidates in a byte stream

The [reader](frames.rs) accepts a raw file on standard input. It prints the number of flag-delimited spans containing at least four decoded bytes and ending without a pending escape. A terminal flag opens the next span even when the preceding one was aborted. The [exact task](REQUIREMENT.md) is a preliminary scan based on [RFC 1662](https://www.rfc-editor.org/rfc/rfc1662.html#section-4.2). An acceptable span may have a bad checksum, a bad header or an overlong payload. Its presence does not establish receipt of a valid PPP frame. The [Linux asynchronous receiver](https://github.com/torvalds/linux/blob/master/drivers/net/ppp/ppp_async.c) illustrates the handling of two adjacent escapes in a receiver with additional responsibilities.

[System V bytes](sysv.bin) · [Windows bytes](windows.bin) · [Policy](spans.ft01) · [Lower bound](spans.sl01) · [System V state map](sysv.sf01) · [Windows state map](windows.sf01)

[Live diagnostics](detail/README.md) · [State and time comparison](detail/MEASUREMENTS.md) · [Instruction schedules](detail/SCHEDULES.md)

## Try the reader

Use a trusted checkout and Rust on x86-64 Linux or Windows. These POSIX shell commands start in this directory. Set `S` to an absolute path to [Splendida e782c89](https://github.com/KirtusJ/Splendida/tree/e782c89492735922128bf41ee9c77c48a781b680). Use byte-preserving pipes for files. No external Rust crates or Python are required to run the reader.

```sh
set -eu
out=$(mktemp -d)
build() { rustc --edition=2021 -Dwarnings -O -Coverflow-checks=yes "$@"; }
build --crate-name emperor_fold --crate-type rlib ../../src/lib.rs -o "$out/libemperor_fold.rlib"
build --crate-name splendida --crate-type rlib "$S/src/lib.rs" -o "$out/libsplendida.rlib"
reader() {
  build frames.rs --extern emperor_fold="$out/libemperor_fold.rlib" \
    --extern splendida="$out/libsplendida.rlib" "$@"
}
reader -o "$out/count"
reader --test -o "$out/tests"
"$out/tests" --nocapture
printf '~123}}~' | "$out/count"       # 1
printf '~1234}~' | "$out/count"       # 0
printf '~1234}x~' | "$out/count" --detail-at 6
```

The [binding](linked.rs) embeds the reviewed binary source files in executable text through Rust [constant assembly operands](https://doc.rust-lang.org/reference/inline-assembly.html). It checks address, content and trailing trap padding, runs the static type checker, and then checks the semantic certificate against the linked bytes. Each call uses a live immutable slice and a represented state. The driver replays the abstract transitions before committing each result. Its speed includes this extra work. Use only the reviewed programs and a trusted toolchain with readable, immutable executable text. Do not replace them with untrusted code.

## Why ten states

At a cut the information is one of the following.

| Control | Meaning | Encoded byte |
|---|---|---:|
| U | No flag yet | 0 |
| N0 through N4 | Normal, length saturated at four | 1 through 5 |
| P0 through P3 | Pending, length saturated at three | 9 through 12 |

A pending escape with three preceding bytes has the same future as one with four or more. A flag aborts either and every other byte completes the fourth or later byte. This merge is invalid for **normal** mode. A flag distinguishes N3 from N4.

All ten possibilities occur at offset five with zero reports. For U use five ordinary bytes. Otherwise pad with flags on the left of the indicated number of ordinary bytes and an optional trailing escape. Suffixes of zero through four ordinary bytes followed by a flag distinguish U and the lengths. For each i from zero to three, use an escape followed by 3 − i ordinary bytes and a flag to distinguish Ni from Pi. Only Pi reaches four on this suffix. This is a [minimum even with position and count feedback](https://github.com/KirtusJ/Splendida/blob/53f9a640aa484ef161ac4a8f54418ee59be2bd36/docs/states.md). The [packed scanner](../../packed/README.md) has only eight carry states. It cannot handle this exact online interface by itself. A different reporting schedule or extra retained information changes the problem.

## Native representation

The 126-byte [ER01](../../REGISTER.md) body works in three scratch lanes. It compares the combined mismatch `(byte XOR 126) OR (state XOR 5)` to zero, emitting one bit. Now N4 and N3 have the same remaining transition, so it folds byte 5 into 4. A flag forces temporary index 6. An introducer with normal synchronized state selects the previous encoded length with bit 3 set. All other cases use the low three bits to index the nibbles of `01554320` in hexadecimal, least significant first. Entry 0 keeps U, entries 1 through 4 advance, and 6 resets to N0. Index 6 never survives a byte.

Read only the low 32 length bits and low eight seed bits. Consult the [System V clarification on excess bits](https://gitlab.com/x86-psABIs/x86-64-ABI/-/merge_requests/61) and [Microsoft's calling convention](https://learn.microsoft.com/en-us/cpp/build/x64-calling-convention). The System V entry copies ESI to EDX and zero-extends DL before that copy. The Windows entry zero-extends R8B and tests EDX. The countdown uses EDX. The pointer has full width.

## Reproduce the checks

```sh
(cd ../.. && cargo build --locked --offline --release)
(cd "$S" && cargo build --locked --offline --release)
b="$S/target/release"
replay() {
  python3 -IBSO replay.py ../../target/release/emperor-fold "$b/splendida-fold" \
    "$b/splendida-states" "$out/count" --cascade "$b/splendida-cascade" "$@"
}
replay
# Optional literal model proofs with the pinned Lean toolchain
(cd "$S/proof/lean" && lake build Splendida.RegisterProof Splendida.StateEvidence Splendida.RowSession)
replay --lean "$S/proof/lean"
```

The [process test](replay.py) compares entire replies, reconstructs state certificates and rejects a changed successor. In that example the static types and **all immediate output bits** still agree. The original stays unsynchronized on `12345~` and reports zero. The altered low nibble changes the successor from U on the first byte, leading to one report. Only the model reads the altered bytes.

* The [native tests](tests.rs) checked both ABIs, every state and byte, empty calls, refusal of unrepresented states, injected callback failures, 265,720 words through length eleven over the three byte classes and 3,055,786 splits. A second algorithm first separates spans at flags, then consumes escape pairs.
* Optional `python3 -B processor.py` with Capstone 5.0.9 and Unicorn 2.1.4 reuses the [register emulator](../utf8/processor.py) on just the pinned binaries. The reference run checked 5,240 calls per ABI on the compact code plus 6,288 per ABI on each of five detailed variants, 73,360 in total with variable upper bits, flags and input placement. It checked reads, preserved registers, result and return. This is sampled emulator evidence.
* The standalone proofs checked ten rows for each ABI and the ten-state bound. The optional [Lean replay](https://github.com/KirtusJ/Splendida/blob/e782c89492735922128bf41ee9c77c48a781b680/docs/register.md) checked literal decoded-model claims for both images and the independent state bound. Neither route proves the Rust compiler, packet convention, whole x86 implementation or linker.

## Initial implementation cost

The instruction grammar, checker, representation proof, state bound rules, receipts and resource limits are unchanged. New work included the binary bodies, policy, binding, reader and tests. Body sizes including the frame are 166 bytes on Windows and 168 on System V. The policy occupies 110 bytes, each representation 16 and the lower-bound certificate 95.

The problem was proposed at about 17:05 UTC on 21 December 2026. Selection, reading the specification and designing an encoding preceded the requirement commit at 17:11:32. Both standalone checks and state synthesis passed at 17:12:01. A mismatched Rust panic strategy first blocked the executable. Compiling the libraries with the same settings as the reader resolved it at 17:13:47. Initial literal proof replay finished at 17:14:15, native tests at 17:14:27 and process tests at 17:14:55. The later emulator run ended at 17:16:20. These elapsed intervals overlap and include automation. They do not measure human labor. The new composition work is a separate experiment.
