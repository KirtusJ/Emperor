# Verified routing of one-byte transitions

An event can trigger hundreds of small operations. Checking each operation
alone says nothing about which values reach its arguments. This host
checks the proposed connections against a separate source graph, then
executes only a fixed, linked P64F leaf on misses. No executable is read
from a packet.

[Host](route.rs) · [Boundary tests](test.rs) · [Splendida checker and proof](https://github.com/KirtusJ/Splendida/blob/main/docs/circuit.md) · [Measurements](#measurements)

## Construction

The receiver chooses the ordered set of eight-state FT01 tables, an
acyclic graph of one-byte calls and the output order. Slot 0 is the
unrestricted external byte, slots 1–8 the constants 0–7 and the next r
slots the previous registers. Each call consumes a seed and an input
byte and appends two named slots, the new state and pulse. The first
r outputs become the next register vector **simultaneously**.

1. `Proposal::make` expands rows and may share calls with identical
   policy indices and identical ordered, already remapped inputs.
2. `bind` takes the receiver's requirements again. Splendida independently
   checks both graph orders, all shared calls, every projected wire and
   every P64 byte. Binding then checks the exact linked P64F image, ABI
   and immutable, aligned rows. An identical but wrongly specified source
   and proposal can still agree.
3. A session borrows this fixed plan and has private scratch. Every
   register must be below 8. The cache is optional and initially empty.
   Entry i is local to one gate in one session. Reuse requires the **full
   input byte and seed**. Execution mode is fixed by the session type.
   On error the caller's output remains unchanged. Recreate the session
   when changing plans.
4. The native path calls `Binding::step` with exactly one byte for
   each miss. The data-only Rust loop is an explicit control with no
   load fence. It does not dispatch the linked leaf.

[Common-subexpression elimination](https://compcert.org/doc/html/compcert.backend.CSE.html)
and [memoization](https://arxiv.org/abs/1106.0478) supply relevant precedent.
This host proposes only structural sharing and a one-entry cache.
No worker shares a mutable cache with another. Allow for setup allocations,
an O(number of calls) traversal even on hits and one optional pair per node.
Caching changes the memory-access trace and timing. Use only when those
observations are permitted. No constant-time, hard real-time or interrupt
guarantee follows. The abstract proof does not verify this Rust runtime.

## Reproduce the controls

From this directory with a sibling Splendida checkout, a Rust toolchain
supporting `slice::as_chunks`, Python 3.10+ and x86-64 Linux or Windows:

```sh
set -eu
o=$(mktemp -d)
build() { rustc --edition=2021 -Dwarnings -O -C overflow-checks=yes -C strip=none "$@"; }
build --crate-name emperor_fold --crate-type rlib ../src/lib.rs -o "$o/libemperor_fold.rlib"
build --crate-name splendida --crate-type rlib ../../../../../Splendida/src/lib.rs -o "$o/libsplendida.rlib"
build --crate-name emperor_linked --crate-type rlib ../packed/binding.rs \
  --extern emperor_fold="$o/libemperor_fold.rlib" --extern splendida="$o/libsplendida.rlib" -o "$o/libemperor_linked.rlib"
host() { build -L "dependency=$o" --extern splendida="$o/libsplendida.rlib" --extern emperor_linked="$o/libemperor_linked.rlib" "$@"; }
host --test test.rs -o "$o/test"
"$o/test"
host locality.rs -o "$o/locality"
"$o/locality" --measure
python3 -IBSO report.py
```

On Windows append `.exe` to program paths. The small graph test covers
both ABIs, sharing on and off, 64 register pairs and all 256 event bytes.
It interleaves otherwise identical byte patterns with opposite pulses.
The negative changes a valid pulse input to a valid state input.
Each local policy is intact and the graph check refuses the change.

## External application

[Breakwater 01](breakwater.py) is an optional input. The original ZIP and
recording are separate materials. With the exact archive available, run:

```sh
host breakwater.rs -o "$o/breakwater"
python3 -IBSO breakwater.py /path/to/Breakwater-01.zip "$o/breakwater" --measure
```

Supply only a trusted local build as the executable argument. The adapter
pins the archive length and digest, compares the disk descriptors against
the separate source network, checks the initialization and output pins,
and translates the sparse numbering to consecutive slots. It reads data
without extracting files or running supplied scripts. The numeric stream
on stdin is private test input. It is not a new Emperor exchange format.
Both manifests come from the same archive. Agreement does not authenticate
a specification.

The disk combines EF01 and P64F calls. The host replaces **all** 576 calls
by P64F on the corresponding policies for an equal-footing comparison.
Both calling conventions reproduce 87 observed bytes per event from a
command-level oracle. The 121-event recorded trace, a 4,096-event mixed
case and a 561-event intermittent request case start independently. The
strict reader requires the exact capture length and rejects each 1–88
byte trailing fragment. Rewind covers logical state only.

An intermittent requester can starve. Keep all three jobs awake. Give
job 0 alternating notes and rests over eight positions, both rivals
nonzero notes throughout their periods 7 and 5, and set the initial
cursor to job 2. Start on the current phases, then advance before
arbitration. Jobs 2 and 1 alternate grants while job 0 requests every
other arbitration without winning. The full vector returns after 280
steps. This is a legal logical seed. Keyboard reachability is a separate
question. [Continuous service](https://github.com/KirtusJ/Splendida/blob/main/docs/grant.md)
requires the request to persist through three consecutive arbitrations
and the intervening cursor updates to hold.

## Measurements

Two captures on a shared Intel Core i5-10210U, Windows x86-64, Rust
1.100.1 GNU target. Times are medians in microseconds per logical event,
in capture order. Slash-separated values are two runs, not a confidence
interval. Each of eight rounds rotates the four methods, with a fresh
session and output comparisons inside the timed trace. Setup and plan
verification are outside. [Raw data](measurements) and [audit](report.py).

| 121 recorded events | All linked | Shared | Shared and cached | Unfenced host control |
|---|---:|---:|---:|---:|
| System V | 23.360 / 37.806 | 24.914 / 39.029 | 6.967 / 12.533 | 4.064 / 6.401 |
| Windows | 27.586 / 34.821 | 27.712 / 40.121 | 8.288 / 12.809 | 4.848 / 6.378 |

Sharing reduced 576 calls to 560. The trace required 69,696 original
calls, 67,760 with sharing and 6,149 with caching. Sharing alone was
sometimes slower. The host control won these timing comparisons. Neither
run times the booted guest, keyboard, rendering or audio. The report
checks the recorded counts and full schedules. Recompute the counts
with the archive to test the underlying observations.

The [locality control](locality.rs) uses a 128-gate chain and the same
4,096 events in two orders after a two-event warmup. Both orders use
2,048 copies each of 0 and 255. Twelve rounds rotate four treatments.
In two blocks, caching reduced calls from 524,288 to 256 and time from
8.908 / 8.794 to 1.386 / 1.370 microseconds per event. Alternating the
same inputs produced **no hits**, with 9.340 / 9.510 cached versus
8.469 / 8.542 uncached. Repeated inputs alone are insufficient.
