# Comparing the two Rust receivers

Use separate, trusted checkouts of Emperor and [Splendida at the tested revision](https://github.com/KirtusJ/Splendida/tree/01aaf9d28d2a977274122fa7701cdd4b26b977e3) side by side. From this directory on x86-64 Linux, using Rust 1.100.1, run the following. The same test runs under Windows with a native output name. These rules are optional interoperability tests. The checker itself has no dependency on Splendida.

```sh
mkdir -p target
peer=../../../../Splendida
rustc --edition=2021 -O -Dwarnings -C overflow-checks=yes --crate-name emperor_fold --crate-type rlib src/lib.rs -o target/libemperor_fold.rlib
rustc --edition=2021 -O -Dwarnings -C overflow-checks=yes --crate-name splendida --crate-type rlib "$peer/src/lib.rs" -o target/libsplendida.rlib
rustc --edition=2021 -O -Dwarnings -C overflow-checks=yes cross/check.rs \
  --extern emperor_fold=target/libemperor_fold.rlib --extern splendida=target/libsplendida.rlib -o target/cross
target/cross
```

The [driver](cross/check.rs) treats every candidate as data. Emperor decodes a list of operations with a type environment. Splendida processes all inputs of one row at once while checking the instruction forms. They share a written specification and development context. They do not share the parsing or evaluation implementation.

## Decision comparison

The Splendida side is given a valid one-state table and map. A step mismatch means it accepted the instruction shapes but the semantics did not match the chosen table. Count this as structural acceptance only. With this convention the two readers agreed on each of the following records on the Windows GNU host.

| Population | Records | Accepted as typed |
| --- | ---: | ---: |
| Every single-byte replacement by a different value in the six fixtures | 102,765 | 4,294 |
| Field variations in small constructed functions | 272,384 | 392 |

The second population varies register fields, group digits, conditional results and immediate values for both conventions. Some records can coincide. They are neither unique programs nor a sample from a specified distribution. Acceptance of a changed file need not preserve its meaning.

## Transition comparison

For each of the six examples and 256 deterministically constructed functions the driver converts the first implementation's entire step function to a canonical FT01 table over all 256 states. The second implementation must agree for every state and input byte, including those unreachable from zero. A final-row policy edit must produce a step disagreement. The generated bodies alone give 16,777,216 compared transitions. The examples add 393,216.

The comparison observed no disagreement. It cannot rule out a shared error or establish a general refinement between the Rust implementations and [the Lean reader](https://github.com/KirtusJ/Splendida/blob/01aaf9d28d2a977274122fa7701cdd4b26b977e3/proof/lean/Streaming.md). Decoder agreement, the finite machine tests and the conditional theorems answer different questions.
