# State representation and scan cost

[Reproduce](#reproduction) · [All 726 measurements](placement.csv) · [Benchmark](../compare.rs) · [Summary calculator](../report.py)

Retaining twelve rather than ten states shortened the body of the framing scan by 22 bytes. The ten-state machine is minimal for this output contract. It needs extra instructions to maintain its two state merges. Both representations already fit in one byte. Neither result implies a minimum code length.

## Compared implementations

* **Compact** uses 126 bytes in the loop body. It drops the pending bit before synchronization and combines two pending lengths.
* **Detail** uses 104 bytes. It drops the normalization of state 5 to 4 and the guard that suppresses an escape in state 0. The transition table grows from 110 to 131 bytes, and the representation from 16 to 18. The System V and Windows functions occupy 146 and 144 bytes. Its machine-readable [map](spans.fc01) is the identity on all twelve state pairs.
* **Inert** retains 126 bytes and the detailed semantics. Change the two tested state values to 7, a value excluded at the respective points. The exact detailed policy and state maps must pass unchanged on both [System V](inert-sysv.bin) and [Windows](inert-windows.bin). Giving the original compact function this same obligation fails. These are separately checked control images.
* **Rust** uses two ordinary implementations of the detailed transition. One directly follows the cases. One forms masks and a bounded increment. Each uses the same native argument and result convention, preserves the carry between chunks and is separately compiled as a non-inlined routine. These are software controls outside the Emperor grammar. Neither is an upper bound on optimized Rust performance.

## Measurements

One Core i5-10210U, Windows 11 x64, rustc 1.100.1 (LLVM 23.1.5, GNU target), host-specific optimization. A local run on 21 December 2026 used a single logical processor (mask 16). Values are median elapsed ns per input byte, except the ratio column. Ranges span the three placements. The ratio is the median of paired compact times divided by detailed times within each placement. A value over 1 favors Detail. Read the [CSV](placement.csv) for order, number of calls, byte count, elapsed nanoseconds, event count and final raw state.

| Input | Compact | Detail | Inert | Paired ratio | Rust direct | Rust bits |
|---|---:|---:|---:|---:|---:|---:|
| flat | 4.379–4.433 | 3.846–3.910 | 4.376–4.473 | 1.122–1.147 | 0.997 | 3.008 |
| flips | 4.397–4.440 | 3.841–3.866 | 4.402–4.427 | 1.136–1.152 | 1.108 | 2.989 |
| delimiters | 4.374–4.458 | 3.865–3.896 | 4.395–4.431 | 1.131–1.150 | 4.852 | 3.001 |
| uniform | 4.391–4.456 | 3.820–3.878 | 4.396–4.442 | 1.134–1.163 | 0.995 | 3.039 |
| stuffed | 4.407–4.428 | 3.837–3.873 | 4.398–4.433 | 1.139–1.153 | 0.983 | 3.006 |
| tiny | 4.548–4.593 | 3.997–4.045 | 4.495–4.551 | 1.128–1.158 | 1.802 | 3.463 |

The intended workload was a long offline stream in 8,191-byte chunks. Before measurement, the decision rule for choosing a faster native representation required a paired ratio above 1.05 in each long case at two or more placements and a lower decile above 1, with no decisive control loss. Across all fifteen long cases and placements, the median ratio ranged from 1.122 to 1.163 and the smallest lower decile was 1.028. Detail also beat the equal-length control at each placement. Both Rust programs beat Detail on most inputs. The faster Rust choice depended on the data. **Prefer Rust for speed on this evidence.** The native example offers a separate check on the exact delivered bytes.

The comparison supports removing the two sequences in this implementation. It cannot separate recurrence latency from instruction pressure. In particular, there is no branch on state inside any Emperor body. No hardware counters, energy measurement or second processor were used. The measurement excludes initial checking, linking, independent replay, CLI overhead, migration and file I/O. Safety requires retaining the checks at the application boundary.

## Procedure

1. Statically bind only the reviewed local images. Check the RX address, all bytes, padding, ABI, type derivation, state representation and transition table before a call. Align each read instruction at offset 0, 12 and 22 modulo 64. The last two placements put the near loop branch across a 32-byte boundary for the 104- and 126-byte bodies respectively. The assembler fills space **before** each symbol. Rust uses compiler placement (CSV marker 64).
2. Generate one deterministic buffer per workload. Each long run has 192 chunks. Flat repeats a data byte. Flips repeats the escape byte before synchronization. Delimiters samples escape twice as often as flag or ordinary data. Uniform uses the low byte of a deterministic xorshift generator. Stuffed uses flags and transparency encoding on generated payloads. Tiny carries state through 65,536 chunks of 1–16 bytes. None of these inputs assesses real link traffic.
3. Check each call against a reference outside timing. Warm all implementations, then shuffle workloads and methods within each of eleven measured rounds. Each timed traversal checks its final result after stopping the clock. Consume the result using [Rust's black box](https://doc.rust-lang.org/std/hint/fn.black_box.html). It is a best-effort compiler hint. [Google Benchmark's random interleaving](https://github.com/google/benchmark/blob/main/docs/user_guide.md#random-interleaving) motivates the ordering. The second and tenth observations in the sorted eleven paired ratios serve as the deciles. No independence or significance claim.

The [follow-up](SCHEDULES.md) adds two stronger software controls and a one-byte instruction comparison. The shared runner was generalized after the original measurements. It keeps this input schedule as its no-argument mode. Generated Rust code, placement and timings can change when rebuilding.

## Reproduction

Start in the [frame directory](../README.md#try-the-reader) with its two local libraries and `out` path prepared.

```sh
rustc --edition=2021 -Dwarnings -Coverflow-checks=yes -Copt-level=3 -Ctarget-cpu=native \
  compare.rs --extern emperor_fold="$out/libemperor_fold.rlib" \
  --extern splendida="$out/libsplendida.rlib" -o "$out/compare"
"$out/compare" > "$out/placement.csv"
python3 -IBSO report.py "$out/placement.csv"
python3 -IBSO report.py detail/placement.csv
```

For a placement-controlled experiment, use the operating system to select an available logical processor. The executable itself does not change affinity. The timing and emitted Rust instructions will differ across machines and toolchains.
