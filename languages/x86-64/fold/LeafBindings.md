# Which bytes does a fixed reader call?

The UTF-8, mailbox, block and desktop readers build their native functions from reviewed binary fixtures. Each reader calls a named function. It accepts no executable input at runtime. A file in the source tree that supplies a function is part of the trusted build, so review it before compiling.

| Reader | Source of the linked code | Check before the first call |
|---|---|---|
| [CR LF pairs](desktop/counter.rs) | Host ABI from [examples](examples/) | Linked address, extent and all bytes. The standalone CLI checks the link before reading stdin. |
| [UTF-8](applications/utf8/fixed.rs) and [mailbox](applications/mbox/fixed.rs) | Both local ER01 fixtures per reader | Link checks plus Emperor and Splendida over the linked slice |
| [Original](applications/blocks/fixed.rs) and [compact](applications/blocks/specialization/compact.rs) blocks | Both local EF01 fixtures per layout | Link checks plus both receivers in the [switching reader](applications/blocks/specialization/stream.rs) |
| [Packed tables](packed/linked.rs) | Four fixed fenced assembly bodies | Linked address and extent plus both fenced receivers over the actual text and table |

## From fixture to call

[The emitter](static_leaf.rs) gives each included fixture an exact Rust array length. It emits the complete little-endian words followed by the 4-, 2- and 1-byte parts of the remainder. A changed file length fails compilation. No padding is part of the leaf.

[The symbol checks](leaf_symbols.rs) compare the callable address with the readable label and the expected end with the actual end label before forming a Rust reference. The fixed fixture bindings also compare the whole slice with the build input and cache the result for that immutable mapping. Linux assembly marks the labels hidden, types the callable entry as a function and its read alias as an object, and records their actual sizes. A toolchain that redirects the function address to a different location can cause a refusal.

The three replaying applications pass this slice to the receivers. At dispatch the ABI, profile, seed and slice must agree with a named implementation. [The copy test](applications/leaf_request.rs) obtains a valid proof for a separate allocation with identical bytes. Each reader declines the request, preserves the cursor and accepts the original linked image. Per-chunk replay still checks the returned count and state.

The desktop reader and standalone timing wrappers check the link without adding a proof dependency. Earlier timings describe their respective builds. Rebuilding can change call overhead and layout. The platform must provide readable, immutable executable text, stable addresses and the declared calling conventions. These checks do not authenticate the build inputs or loader, protect against later mutation, or establish that the policy is correct.

## Check a build

The [artifact checker](tests/leaf_layout.py) reads unstripped Windows GNU PE32+ or Linux ELF64 files without loading or executing them. It requires one entry, readable alias and end label per leaf, compares their section and offsets, checks permissions and compares the exact bytes. For packed loops it derives the fenced form from the matching unfenced fixture. For ELF it also checks the mapped segment, types, sizes and absence of exported definitions. A linker may turn a hidden symbol into a local symbol. Windows builds without a COFF symbol table still have the Rust link checks.

Run in this directory in a binary-safe POSIX shell with Rust 2021 and Python 3. Use a sibling Splendida checkout compatible with the [reader builds](applications/blocks/specialization/STREAM.md). Set `suf=.exe` on Windows GNU.

```sh
set -eu
suf=${suf:-}
out=$(mktemp -d)
build() { rustc --edition 2021 -O -Dwarnings -C overflow-checks=yes -C strip=none "$@"; }
build --crate-name emperor_fold --crate-type rlib src/lib.rs -o "$out/libemperor_fold.rlib"
build --crate-name splendida --crate-type rlib ../../../../Splendida/src/lib.rs -o "$out/libsplendida.rlib"
pair() { build -L "dependency=$out" --extern emperor_fold="$out/libemperor_fold.rlib" --extern splendida="$out/libsplendida.rlib" "$@"; }
build desktop/lines.rs -o "$out/lines$suf"
pair applications/blocks/specialization/stream.rs -o "$out/stream$suf"
pair applications/utf8/count.rs -o "$out/count$suf"
pair applications/mbox/mail.rs -o "$out/mail$suf"
pair --crate-name emperor_linked --crate-type rlib packed/binding.rs -o "$out/libemperor_linked.rlib"
pair --extern emperor_linked="$out/libemperor_linked.rlib" packed/reader.rs -o "$out/reader$suf"
python3 -IBSO tests/leaf_layout.py --self-test
python3 -IBSO tests/leaf_layout.py "$out/lines$suf" "$out/stream$suf" "$out/count$suf" "$out/mail$suf" "$out/reader$suf"
```

The self-test exercises inert metadata, including truncated headers, invalid section and string offsets, differing addresses, wrong extents and altered bytes. The five-file check covers 13 entries in the selected build. Rebuild the application sources with `--test` to exercise the runtime checks. For the packed layout, also build `packed/binding.rs` with `pair --test`. The reader's separate test covers interrupted reads while looking for an extra table byte.
