# Counting member occurrences in a JSON document

[Run](#run) · [Proof](Proof.lean) · [Measurements](STUDY.md) · [64-byte experiment](Blocks.md) · [Rechecked stream and C, C++ and Rust comparisons](race/README.md) · [Table](members.ft01) · [Windows](windows.bin) · [System V](sysv.bin)

Given a well-formed UTF-8 JSON document, this reader counts **every object member at every depth**, including objects inside arrays. It counts a repeated name twice. It ignores colons in quoted strings. Use it for corpus statistics on data whose validity is established independently.

For a streaming **state and count** pair without treating an unfinished string as a parse failure, see the [checked reduction CLI](race/README.md#run-the-counter). The following examples use the original command.

**The reader does not validate JSON.** It reports an unfinished string as an error, but a bare colon succeeds with a count of one. A successful count cannot establish validity, distinct field names or the size of an object after a parser discards duplicate names. [RFC 8259 §4](https://www.rfc-editor.org/rfc/rfc8259.html#section-4) describes both member syntax and the interoperability issue.

## Run

Use trusted checkouts, readable immutable executable text and Rust on x86-64 Windows or Linux. Start here with `S` set to an absolute path to [Splendida 3a8ac9d](https://github.com/KirtusJ/Splendida/tree/3a8ac9daa874eeea330b6314bc44caceccec1fe3). The commands use a POSIX shell. The reader has no Python, Lean or third-party crate dependency.

```sh
set -eu
out=$(mktemp -d)
build() { rustc --edition=2021 -Dwarnings -O -Coverflow-checks=yes "$@"; }
build --crate-name emperor_fold --crate-type rlib ../../src/lib.rs -o "$out/libemperor_fold.rlib"
build --crate-name splendida --crate-type rlib "$S/src/lib.rs" -o "$out/libsplendida.rlib"
app() {
  build --extern emperor_fold="$out/libemperor_fold.rlib" \
        --extern splendida="$out/libsplendida.rlib" "$@"
}
app members.rs -o "$out/members"
printf '%s' '{"a":"a:b","a":[{"nested":0}]}' | "$out/members"
printf '%s' '{"a":"a:b","a":[{"nested":0}]}' | "$out/members" --indexed
```

Both calls print `3`. The [entry binding](linked.rs) accepts only the fixed linked code, after comparing the address, instruction bytes and padding and checking the type derivation and state certificate. Each call uses the length of a live immutable input slice. Never replace the embedded programs with untrusted bytes. The [reader](members.rs) checks the reported count and ending state of every chunk before accepting progress. Require a successful process exit. For long inputs the optional [index](https://github.com/KirtusJ/Splendida/blob/61cbc40a006951976e05e22328abb57ac361688b/docs/indexed.md) amortizes a 512-byte table and the cost of checking it. For very short inputs the [original replay was faster](STUDY.md).

## Binary contract

The event is a colon observed outside a string. The three rows below are a total transition function, defined even on partial documents. Each cell gives the next state. Only the starred edge emits.

| State | Native byte | Double quote | Backslash | Colon | Other |
|---|---:|---|---|---|---|
| Outside | 0 | Inside | Outside | Outside * | Outside |
| Inside | 1 | Outside | Escaped | Inside | Inside |
| Escaped | 3 | Inside | Inside | Inside | Inside |

The escape state lasts one byte. After an escape of `u` the four following hexadecimal digits are ordinary string data. Unescaped UTF-8 continuation bytes cannot be ASCII punctuation. The three abstract states have IDs 0, 1, 2. Their native representation is 0, 1, 3. Starting from reset, empty input, a quote, and a quote followed by backslash reach the three states. A colon separates Outside from either other state. A quote then a colon separates Inside from Escaped. The [lower bound](members.sl01) is for the full byte transition task with all possible continuations.

[ER01](../../REGISTER.md) accepts the 87-byte loop in each function. The loop checks the joint event condition by ORing the state with the input XOR 58. It marks backslash in state 1 by setting bit 2. It then toggles bit 0 for a quote. Register substitution with `0x00301110` maps both possible escaped intermediates to 1 and the marked entry to 3. There is one input read and no external lookup in the function. Rust performs its independent policy check separately.

## Evidence

```sh
app --test members.rs -o "$out/tests"
"$out/tests"
(cd ../.. && cargo build --locked --offline --release)
(cd "$S" && cargo build --locked --offline --release)
b="$S/target/release"
check() {
  python3 -IBSO verify.py ../../target/release/emperor-fold "$b/splendida-fold" \
    "$b/splendida-states" "$out/members" "$@"
}
check
# Optional proof replay using the pinned Lean toolchain
(cd "$S/proof/lean" && lake build Splendida.RegisterProof Splendida.ReplayIndex Splendida.StateEvidence)
check --lean "$S/proof/lean"
(cd "$S" && python3 -IBSO tests/index_replay.py)
```

* [Native tests](tests.rs) exercise each seed and byte, all four-class words through length eight from all three starts under both ABIs, cuts inside escaped strings and rollback on an incorrect answer. The [process suite](verify.py) preserves duplicate keys via [Python's pairs hook](https://docs.python.org/3/library/json.html#json.load). A changed instruction targeting semicolon still type-checks, but its policy check fails. The changed code is never run.
* [Optional emulation](processor.py) uses Capstone 5.0.9 and Unicorn 2.1.4. Run `python3 -B processor.py`. The checked examples include empty, maximum page-sized and arbitrary bytes at both ends of a page. There were 1,572 calls per ABI.
* [The Lean application theorem](Proof.lean) counts member productions by induction, checks the lexer against the literal FT01 table on every state and byte, and proves the count and read trace for the two literal decoded programs. The process compares all 312 emitted bytes to the two binaries, two certificates and policy. For a whole-document machine call the length fits in 32 bits and the address range must fit. The table theorem has no document length bound. Real readers carry state across calls.
* The inductive syntax is a permissive superset by design. It allows arbitrary guarded primitive words and padding, plus any protected byte in a string. This eliminates the need to model number conversion, whitespace classification or Unicode decoding in a counting proof. The mapping from standard JSON tokens into this grammar is a specification argument. No full RFC parser or formal inclusion theorem is supplied.
* The [separate index proof](https://github.com/KirtusJ/Splendida/blob/61cbc40a006951976e05e22328abb57ac361688b/proof/lean/tests/Index.lean) checks one concrete candidate and two adverse variants. The Rust cache is used in the acceptance decision. The pointwise validation and shared fixture do not give a general formal refinement from Rust to Lean. The proofs also assume the decoded instruction meanings, the ABI, a suitable buffer and correct loading.
