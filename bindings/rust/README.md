# Desktop integration

The editor holds a byte buffer. Its caller chooses a limit independently. The [Rust binding](desktop.rs) builds a binary request, invokes a trusted local [Splendida](https://github.com/KirtusJ/Splendida) checker and returns an owned, immutable snapshot only when both the process status and the exact reply agree. No program text, template expansion, compiler, file reopen or execution of proposed bytes is involved in that interaction.

## Try it

Build the standalone Splendida executable once in its own checkout with `cargo build --release --offline --locked`. From the Emperor root run the following with Rust 2021 edition support. Supply the absolute path of your own build. On Windows add the executable extensions.

```sh
rustc --edition 2021 --test bindings/rust/desktop.rs -o desktop-test
./desktop-test
rustc --edition 2021 bindings/rust/example.rs -o example
./example /absolute/path/to/Splendida/target/release/splendida
```

The [example](example.rs) changes the editor buffer after checking, tests a different bound and sends bytes commonly affected by text conversion. The Windows run passed with the standalone executable and separately with the optional Lean executable. Both use the **System V** source profile. The host process may run on Windows without changing the target of the checked program.

## SP01 wire contract

One request per process. Send binary data to standard input, then close it. The first four bytes are `53 50 30 31`. Next are the four bytes of the receiver's unsigned limit in little-endian order. The rest is one complete [source buffer](../../languages/x86-64/README.md). Only source lengths 8, 9, 11 and 12 can match. Neither the envelope nor a response is a program.

| Status | Standard output | Action |
|---|---|---|
| 0 | Identical complete request through EOF | Keep the original snapshot only after exact comparison |
| 1 | Four little-endian bytes of the least differing input, one actual bit and one required bit, each represented by a byte | Present a counterexample. Withhold approval |
| 2 | Empty | Unsupported encoding or malformed request. Withhold a semantic verdict |
| 3 | Unspecified | Tool invocation or I/O error. Withhold approval |
| Other, timeout or unexpected reply | Unspecified | No decision. Withhold approval |

The binding validates the form of the witness, checks the required bit at the supplied input and returns a structured disagreement to the editor. It trusts the checker for the program's actual behavior and the minimality of that input. Never detach a witness from its original request. Only a zero status with the entire matching reply can produce the immutable snapshot. The optional kernel replay has separate rejection conventions.

A caller accepting a whole request from the author would allow the author to select the goal. A program checked at 11 is not necessarily valid at 10. An echo from an arbitrary executable proves nothing. Use a locally trusted absolute executable path, trusted dependencies and a controlled launch environment. The binding assumes a single process, small writes and EOF. Its 10-second wait covers process exit only. A child inheriting pipe handles could keep them open. Run on a worker thread. The sample has no process isolation, remote authentication or policy for hostile local writers.

Process startup is avoidable. A Rust application can link the standalone library and call `splendida::sp01::prove(limit, &code)` in memory. That API borrows the exact bytes for the life of the proof.
