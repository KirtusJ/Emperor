# Secondary experiment with resident adjacent-pair workers

How much time elapses when a live slot accepts or refuses a replacement under one fixed policy? On identical queries, what differences appear between replay, native reporting and ordinary precompiled Rust and C? Keep the two questions separate. This experiment excludes model interaction, editing and compilation.

## Reproduce

Use a trusted local x86-64 Windows or Linux host satisfying the [live slot contract](../src/lib.rs). Leave process mitigations in place. Use only the reviewed local builds and public sample inputs. The live host runs checked native leaves in the worker process.

Run [pairs.py](pairs.py) with Python 3.9 or newer from this directory. Supply a directory containing the release [live-pair](worker.rs) binary and the unchanged, parameterized [Rust and C controls](controls/README.md#build-and-check) named `pair-rs` and `pair-c`. All three names end in `.exe` on Windows. Use a new JSON path for each run. Keep failed runs.

For example, with the dependencies in the checked-out build and the local Cargo cache available, a Linux shell can use these commands.

```sh
set -eu
work=$(mktemp -d)
cargo build --manifest-path ../Cargo.toml --release --locked --offline \
  --bin live-pair --target-dir "$work/build"
bin="$work/build/release"
rustc --edition=2021 -O -C overflow-checks=yes controls/pair.rs -o "$bin/pair-rs"
cc -std=c11 -O3 -Wall -Wextra -Wpedantic controls/pair.c -o "$bin/pair-c"
python3 -IB pairs.py --bin "$bin" --out "$work/pairs.json" --repetitions 11
```

With the three Windows executables already in `$bin`, use the following PowerShell command.

```powershell
python -IB pairs.py --bin $bin --out .\pairs.json --repetitions 11
```

The default is 11 repetitions. Use one repetition for a smoke test. Decide the repetition count before inspecting results and report the host, toolchains, flags and any departures from this plan alongside the JSON.

## Schedule

Four processes stay resident. Two run `live-pair` with arguments `replay` and `reports`. The other two run the precompiled controls. Only one request is outstanding at a time. The caller supplies both pair bytes on every request. The live worker also requires a matching open policy.

The policies run in order, first CRLF (13, 10), then the equal pair (255, 255). For each policy the two live processes open variant 0 at generation 0. Every path receives four boundary checks. The prefix ends with the first marker, the suffix starts with the second marker from incoming state 1, an empty input preserves state 1, and a four-byte probe begins with the second marker from state 1. For the equal pair the probe must report four overlapping occurrences. The native worker constructs a fresh cursor per query and realizes state 1 by feeding the first marker once. This exercises an explicit logical boundary without claiming that a cursor survived a swap.

Block 0 warms every path and size. Blocks 1 through N follow the same schedule. Each block visits variant 1 and then variant 0. At each visit each live worker receives two swap requests, one correct and one with the proposed second byte XOR 1. Their order alternates with block, policy and target. Success increments the generation. Refusal leaves it unchanged. After **each** attempt the driver queries the live worker with the four-byte probe to check the active behavior. A final wrong fresh open at the end of each policy returns refusal and generation sentinel 0. This ends the old job.

Each visit includes one steady query per path at each length of 0, 64, 4,096 and 1,048,576 bytes, always from state 0. The CRLF input repeats the eight decimal bytes `10 0 13 10 255 26 7 13`. The equal-pair input consists entirely of byte 255. The empty case includes the cost of the protocol and per-query setup. Both controls keep the same program through both variants.

For zero-based policy index `p`, block `r` and target `v`, let `s = p + r + v`. Visit lengths in cyclic order starting at index `s mod 4`. For length index `j`, take path indices `[0, 1, 3, 2]`, add `s + j` modulo 4 and index into `[replay, reports, rust, c]`. Over four consecutive blocks each path occupies each position for that case. A partial cycle remains in the record.

## Reading the record

* Every exchange has a sequence number, worker command number, phase and wall interval in `request_reply_ns` for a complete reply. The timer starts just before the buffered pipe write and stops after reading the exact reply. It includes flushing, transfers, scheduling and worker processing. The processes have already been launched. Their first commands are flagged separately and may include remaining startup work.
* Only open and swap acknowledgements supply `worker_ns`, `status` and `generation`. The native clock starts after the command header is read. It includes local proposal construction, admission, publication or refusal as applicable, and writing status and generation into the output stream. It ends before writing the elapsed field and the final flush. It is an overlapping interval within the same exchange. Query rows have no internal timer.
* A Python sequential state machine computes the expected count and final state once per distinct case before launching workers. The driver checks every response outside the timed interval. It checks status and generation on every acknowledgement. Short replies, wrong values, a stalled exchange, trailing bytes or a failed worker invalidate the run. Inspect `complete` before using results. A failure leaves the attempted rows and an error where possible.
* `counts` covers all phases. A complete run contains `40 + 96 × (N + 1)` exchanges. Each measured block across the two policies contributes 64 steady queries and 16 swaps, evenly split between acceptances and refusals, plus 16 separate probes. The summaries use only `phase = measure`. Setup, boundaries, warmup, probes and final refusal checks remain in `rows`. No outliers are removed.
* `summary` records sample count, minimum, median and maximum for each measured group. `paired_queries` gives the same statistics for all six pairwise differences in request-to-reply time within the same block, policy, variant and size. Positive means the left path took longer. Individual rounds share a host and processes. The observations include pipe effects and differing checking obligations. They cannot isolate native instruction speed, establish a general language ranking or quantify a security guarantee.
