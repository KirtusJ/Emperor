# Desktop integration

An editor holds a byte buffer. Its caller chooses the required inclusive
threshold independently. [The binding](desktop.rs) copies one supported
buffer into an owned 12-byte array, calls the linked
[Splendida](https://github.com/KirtusJ/Splendida) library on the used slice
and returns an immutable snapshot on success. There is no child process,
temporary source file, dynamic loader or execution of the proposed bytes.

## Run the example

Use sibling checkouts named `Emperor` and `Splendida`. From the Emperor
root on a shell with Rust 2021 support:

```sh
set -eu
out=$(mktemp -d)
rustc --edition=2021 -O -Dwarnings --crate-type rlib --crate-name splendida \
  ../Splendida/src/lib.rs -o "$out/libsplendida.rlib"
build() { rustc --edition=2021 -O -Dwarnings --extern "splendida=$out/libsplendida.rlib" "$@"; }
build --test bindings/rust/desktop.rs -o "$out/test"
build bindings/rust/example.rs -o "$out/example"
"$out/test"
"$out/example"
```

On Windows append `.exe` to the two executable paths. The
[example](example.rs) edits the source after verification and checks
changed limits, unsupported lengths, refused bytes and binary input.
The source profile is System V even on a Windows host.

## Result and trust boundary

- `verify(limit, native)` accepts only 8, 9, 11 or 12 bytes for consideration.
- `InvalidLength` and `Outside` make no claim about program behavior.
- `Mismatch` returns a failing input with actual and required bits. Keep
  that witness with the original input and limit.
- `Verified` owns the compared bytes and limit. Consume the snapshot
  directly. Reopening the author's path would break this association.

Keep the limit under receiver control. A program valid at 11 may be wrong
at 10. The caller trusts its process, build and linked checker, including
the reported behavior and minimality of counterexamples. A snapshot grants
no execution or memory permissions. Independent kernel replay, process
isolation and authentication are separate concerns.

For a process boundary see [Splendida's interface](https://github.com/KirtusJ/Splendida).
An arbitrary executable can echo a request. A caller choosing that interface
must independently authenticate the executable, supervise process lifetime
and bound I/O, including inherited pipe handles.
