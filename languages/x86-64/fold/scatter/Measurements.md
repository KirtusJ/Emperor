# Cost of locating events

[Use the indexer](README.md) · [Native and Rust controls](compare.rs) · [Worker controls](worker_bench.rs) · [Raw observations](samples/)

An Intel Core i5-10210U (4 cores, 8 logical processors) ran these trials on Windows x86-64 with rustc 1.100.1, GNU target, LLVM 23.1.5, optimization and overflow checks enabled. The desktop was shared. Frequency, scheduling, competing work and caches were uncontrolled. Results describe these particular functions and inputs. The tasks return offsets, a count and a final state. A decoder that only counts events has a different contract.

## Sequential costs

[Initial observations](samples/count-first.csv) used the unconditional counting pass at [31066c6](https://github.com/KirtusJ/Emperor/tree/31066c6/languages/x86-64/fold/scatter). Where every input byte has a reserved destination slot, a second traversal is unnecessary. Both current paths take the shortcut. With less room, the native path still checks the entire requirement before its first store.

For three tasks and three event densities at 16 KiB with room for every byte, median paired time ratios (native divided by specialized Rust) ranged from 6.01 to 25.07 initially, and from 3.34 to 10.50 with the shortcut. A control giving Rust the same frame layout, indirect call and return packing gave 3.39 to 10.02. Each row aggregates 131,072 input bytes. The two paths alternate first place over ten pairs. The separate runs compare designs, with no claim of isolated causation. The native programs have ordering barriers and constraints on register use and instruction selection. The specialized compiler output has more freedom.

## Parallel costs

The worker study uses mixed inputs with a deterministic generator, two active bytes every 73 positions and background bytes from a fixed recurrence. Each size begins at the same seed. The table shows median elapsed nanoseconds per input byte at 4 MiB from [expanded.csv](samples/expanded.csv). Each of nine methods ran once in each order position after one discarded comparison round. Short serial calls are repeated to process at least 64 KiB per measurement. Worker rows measure one call apiece. Each timed group is followed by a comparison of the decision and the entire destination with a separate specialized Rust computation.

| Task | Rust | Rust with fences | Direct EW01 | 4 workers | 8 workers | 1 with replay | 4 with replay |
|---|---:|---:|---:|---:|---:|---:|---:|
| LF offsets | 0.505 | 4.615 | 6.071 | 1.913 | 1.207 | 9.206 | 2.723 |
| Gzip candidates | 0.802 | 5.049 | 6.466 | 1.953 | 1.207 | 9.412 | 2.747 |
| QA run starts | 2.196 | 6.238 | 8.686 | 2.716 | 1.645 | 13.342 | 3.899 |

The hand-written Rust ordering control requests LFENCE before a read and on an event before a write. Compiler lowering, code shape and the host boundary differ. This comparison establishes no equivalent security property. The plain Rust loop beat direct EW01 in every row above. Eight workers beat that serial Rust loop on the dense QA case at the price of more resources. No parallel Rust competitor was measured.

Comparing direct EW01 with four workers without replay gives median **paired** time ratios of 3.167, 3.320 and 3.233 respectively. At 16 KiB those ratios were 0.362, 0.399 and 0.499. Thread creation dominates at small sizes. With replay the 4 MiB ratios between one and four spawned workers were 3.381, 3.451 and 3.438. In an earlier run [9ac6860](https://github.com/KirtusJ/Emperor/tree/9ac6860/languages/x86-64/fold/scatter) replay searched compressed policy runs per byte. [Its four-worker medians](samples/base.csv) were 5.219, 5.195 and 9.522 ns/byte. The new binding expands the policy once and checks the expanded cells against the original lookup.

Timing includes worker creation and joins, scratch initialization, local checks, compaction and copying to caller output. It excludes binding, initial buffer allocation, printing and input generation. The CLI may itself spend more time on I/O and formatting than on indexing. No measurements justify a fixed automatic crossover.

## Reproduction

Use the shell functions in the [build instructions](README.md#run-the-indexer).

```sh
viewer compare.rs -o "$out/compare"
viewer --cfg matched compare.rs -o "$out/frame"
stream worker_bench.rs -o "$out/workers"
"$out/compare" > "$out/direct.csv"
"$out/frame" > "$out/frame.csv"
"$out/workers" > "$out/parallel.csv"
python3 -IBSO timing.py "$out/direct.csv"
python3 -IBSO timing.py "$out/frame.csv" frame
python3 -IBSO workers.py "$out/parallel.csv"
```

The scripts check completeness, rotation, call counts and result agreement before reporting. They cannot validate a clock or authenticate a log. Use `samples/room.csv`, `samples/matched.csv` and `samples/expanded.csv` in place of local paths to inspect the supplied observations.

## Research input check

On the pinned [ContactBus and ExposureContrast sources](https://github.com/KirtusJ/Splendida/blob/5acb9e00b592f75f823dcf30f3b24810da2fbca3/examples/order/README.md), the CLI emitted 66 and 97 LF offsets respectively. Repeating each raw file just past 2 MiB gave 48,774 and 47,724. On [Seams.lean](https://github.com/KirtusJ/Splendida/blob/5acb9e00b592f75f823dcf30f3b24810da2fbca3/proof/lean/Splendida/Seams.lean) the counts were 114 and 52,440. Both serial modes, three-worker indexing and four-worker verification matched every unsigned position computed by byte enumeration. These checks exercise transport and offset arithmetic. They say nothing about the contents of a proof.
