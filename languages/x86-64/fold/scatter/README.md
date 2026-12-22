# Write event positions to a caller buffer

EW01 takes a [typed EF01 fold](../README.md) and writes the zero-based offset of each emitted event. The same variable body decides both the count and the positions. The host provides disjoint input and output slices. If there is insufficient space, the function reports the full requirement without committing any output from that call. Each call can resume from the state returned by its predecessor.

[Machine layout](Layout.md) · [Receiver](../src/scatter.rs) · [Fixed bindings](index.rs) · [Costs](Measurements.md) · [Thread grouping](Threads.md) · [Independent model](oracle/README.md) · [Proof transfer](https://github.com/KirtusJ/Splendida/blob/3a8ac9daa874eeea330b6314bc44caceccec1fe3/src/fold/scatter.rs)

## Run the indexer

Use Rust 2021 edition with a current stable toolchain and a linker on x86-64 Linux or Windows. Keep the two checkouts side by side. This POSIX example starts in this directory on Linux. Use [Splendida 3a8ac9daa874](https://github.com/KirtusJ/Splendida/tree/3a8ac9daa874eeea330b6314bc44caceccec1fe3) or a compatible checkout. No Lean installation is required.

```sh
set -eu
s=../../../../../Splendida
out=$(mktemp -d)
build() { rustc --edition 2021 -Dwarnings -O -C overflow-checks=yes "$@"; }
build --crate-name emperor_fold --crate-type rlib ../src/lib.rs -o "$out/libemperor_fold.rlib"
build --crate-name splendida --crate-type rlib "$s/src/lib.rs" -o "$out/libsplendida.rlib"
pair() { build -L "dependency=$out" --extern emperor_fold="$out/libemperor_fold.rlib" --extern splendida="$out/libsplendida.rlib" "$@"; }
pair --crate-name emperor_index --crate-type rlib index.rs -o "$out/libemperor_index.rlib"
viewer() { pair --extern emperor_index="$out/libemperor_index.rlib" "$@"; }
viewer --crate-name emperor_parallel --crate-type rlib parallel.rs -o "$out/libemperor_parallel.rlib"
stream() { viewer --extern emperor_parallel="$out/libemperor_parallel.rlib" "$@"; }
stream reader.rs -o "$out/locations"
printf 'one\ntwo\n' | "$out/locations" lf-byte verify
```

The output is `3` followed by `7` on separate lines. With no matches stdout is empty. Offsets are unsigned decimal byte positions across the complete stream. `verify` replays each 16 KiB or smaller submission against the policy, including output suffixes and state. `index` uses the checked binding without an independent replay per call. Either way only status 0 completes the report. Discard all output on an error. Status 1 means an invalid observation or overflow, 2 a binding failure, 3 usage or I/O failure.

| Selector | What one index describes | Limits |
|---|---|---|
| `lf-byte` | The LF byte, including the LF in CRLF | An unterminated last line adds no event. |
| `gzip-magic-end` | The **second** byte in `1f 8b`. Subtract one for a candidate start. | [RFC 1952, §2.3.1](https://www.rfc-editor.org/rfc/rfc1952.html#section-2.3.1) specifies the two identification bytes. Payload bytes can coincide. This finds candidates and makes no claim about header validity, boundaries or decompression. |
| `qa-run` | First sample of each maximal run where bit 0 or bit 3 is set. Supply **one row** of projected low bytes, one per pixel. | For [Landsat 8–9 Collection 2 QA_PIXEL](https://www.usgs.gov/landsat-missions/landsat-collection-2-quality-assessment-bands) these are fill and high-confidence cloud flags. Decode the raster and select the low bytes first. Start a new invocation for each row. The tool does no geolocation, raster decoding or classification. |

Streaming keeps the seed and adds the preceding **input** length to each position, even for empty event lists. The safe Rust API returns chunk-relative indices. Check the seed domain before treating the beginning of a dataset as a continuation. A chunk can refuse without erasing earlier successful chunks. A failed output device can still contain a prefix. Use a temporary destination and publish only after a successful close if whole-file replacement is required.

## Process a large file with multiple workers

```sh
printf 'one\ntwo\n' | "$out/locations" lf-byte verify --jobs 4
viewer --test parallel.rs -o "$out/work-tests"
"$out/work-tests" --test-threads=1
```

With `--jobs N` (decimal 1 to 32), the reader waits for a full 1 MiB batch or EOF. This mode is for finite input. It changes latency, scratch usage and the maximum number of threads. N bounds logical pieces. [Thread grouping](Threads.md) lets one worker handle adjacent pieces and keeps work on the caller when the batch is small. The [earlier measurements](Measurements.md) used a separate thread per piece. Start with the default for short messages.

The [host adapter](parallel.rs) accepts only bound programs. At construction [Splendida](https://github.com/KirtusJ/Splendida/blob/3a8ac9daa874eeea330b6314bc44caceccec1fe3/src/fold/seams.rs) checks whether each nonempty prefix's final byte suffices to determine its state. For every possible last byte compare the starting transition with the rows reached in one step. Equality of successors suffices by induction. Failure gives two prefixes with the same last byte but different states. Event bits may differ. This is why a split between `1f` and `8b` works, even though the event at `8b` needs context. A policy that requires more history can still run serially. The library binds a specific start at a time. The CLI uses at most two bindings, one per possible incoming state of the listed tasks.

Each worker gets an immutable input subslice and an exclusive, equally long scratch slice of 32-bit indices. The worker checks the count bound, exit state and strict order in range before adding the start offset. In `verify` mode it also replays *all* events against the policy and checks every unused slot. Expansion of the policy rows is compared with scalar lookup during binding. In `index` mode a plausible, strictly increasing list with the wrong offsets can survive the structural checks. A negative test demonstrates that distinction.

The coordinator [joins](https://doc.rust-lang.org/std/thread/fn.scope.html) every started worker before publishing. It visits pieces in increasing source order. At each piece, the number of preceding hits is at most the number of preceding input bytes. Moving hits left with [overlap-safe copies](https://doc.rust-lang.org/std/primitive.slice.html#method.copy_within) therefore cannot overwrite a later source. Reversing the traversal loses a hit in the six-slot test. No sorting, append lock or atomic counter is required.

`Parallel::positions` preserves the destination on returned error or shortage. `collect` lets the CLI consume only a successful scratch prefix. Scratch may always change. A failed spawn or caught worker panic under unwinding aborts that batch. The contract excludes process termination, resource exhaustion that aborts the process, global deadlines and device rollback. Each invocation may create its own threads, with 1 MiB of stack requested per thread. Hosts running many independent jobs must budget across invocations.

## Check a proposed program without executing it

```sh
cargo build --release --locked --offline --manifest-path ../Cargo.toml --bin emperor-scatter
cargo build --release --locked --offline --manifest-path "$s/Cargo.toml" --bin splendida-fold --bin splendida-scatter
et=../target/release/emperor-scatter
sf="$s/target/release/splendida-fold"
st="$s/target/release/splendida-scatter"
src=examples/gzip-sysv.ef01
"$et" derive sysv "$src" > "$out/indices"
"$et" check sysv "$src" < "$out/indices"
"$sf" prove sysv examples/gzip.ft01 "$src" > "$out/map"
"$st" check sysv examples/gzip.ft01 "$src" "$out/map" < "$out/indices"
```

Select `windows` explicitly for that ABI. Treat the program, map and policy as binary data. The two checking commands return 0 for acceptance, 1 for a rejected EW01 image, 2 for an invalid prerequisite, 3 for usage or I/O failure. The first requires the exact image generated from a typed source. The second verifies every source transition and the transfer to the proposed write layout. Neither authorizes installing a file. A policy that misstates the intended computation can pass both.

## Reproduce the controls

```sh
pair --test index.rs -o "$out/processor"
pair --test variety.rs -o "$out/family"
"$out/processor" --nocapture
"$out/family"
python3 -IBSO processes.py "$et" "$sf" "$st" "$out/locations"
```

The processor tests cover both ABIs, including the foreign convention on the same OS. There are 2,621,440 two-byte calls over both ABIs, five task/seed combinations, 65,536 pairs and four output capacities. Other checks cover alignment, dense and sparse events, every two-way cut of the short three-chunk fixture, exact-capacity and short returns, unchanged suffixes, rollback, wrong offsets with the right count, and all 7,304 one-bit corruptions across six fixed proposals under their original source bindings. [Variable-body tests](variety.rs) use the two receivers on 9,216 further inert images plus size extremes. [Process tests](processes.py) rebuild the examples, compare literal aliases, and check 156 streaming file and pipe results plus 144 batched reports and seven malformed worker choices.

No precision or confidentiality requirement follows from these tests. The literal entries require readable immutable executable text and stable foreign calling conventions. Data-dependent branches, varying runtime and output length expose information. See the [host boundary](Layout.md#platform-boundary) before considering a deployment.
