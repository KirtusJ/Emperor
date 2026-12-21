# A length proof at a record boundary

Can a correct comparison keep a diagnostic record intact? On its own it cannot. A predicate admitting every unsigned value through 4,064 is correct for a 4,096-byte destination with a 32-byte header. It will also approve 4,064 when a caller supplies the last index of a **4,065-byte** payload. Only the receiver can compare the declaration with the actual slice.

[Receiver](receiver.rs) · [Test cases](check.rs) · [Plan](PLAN.md) · [Timing design](MEASURE.md) · [Raw observations](sample.tsv)

## The decision

Use `Layout::store` for the ordinary copy. It checks the destination extent, the framing layer's completion signal, the width and equality of the declared and available lengths, and the space left after the header. It mutates only the exact target slice, after the checks.

If a recipient must also review an independently supplied comparison, `Layout::inspect` asks [Splendida](https://github.com/KirtusJ/Splendida/blob/54c97ec61a857ef7690fcfcaf8b48d64bbbb2385/src/sp01.rs) to prove the predicate with the receiver-derived limit. `Reviewed::store` then checks that the current layout is the one reviewed. The proof borrows the original bytes. The receiver never runs them. Both paths perform the full copy checks. A system requiring mandatory review would also have to restrict access to the ordinary path.

* The nine [proposals](PLAN.md) had two matches and seven disagreements. Unsupported input and absent evidence gave different errors. For either monotone comparison, the results at 4,064 and 4,065 decide equivalence. Missing the first value rejects too much. Accepting the second admits too much. This argument fails for a predicate with holes. The test includes one.
* The checker supplies a **first** difference. A limit of 32 is refuted at 4,064, but the earliest disagreement is 33. The test compares the reported first differences with a separate enumeration through 4,065.
* In 16,403 paired cases both paths agreed with a slot-by-slot oracle on acceptance and every resulting byte. These cover actual lengths 0 through 4,097 with matching, incomplete, longer and shorter declarations where applicable, plus six wrong destination extents with two payload lengths each. Three additional declarations above the unsigned 32-bit range failed without writing.
* All eight erroneous caller accounts in the plan were rejected despite passing the numeric test. Two accounts have identical observable inputs. They count as seven distinct cases. Changing the header to 64 bytes invalidated the prior review even for a 13-byte payload. Inspecting a fresh limit of 4,032 restored that use.
* The framing authority matters. A 13-byte slice accompanied by a matching count and a claim of completion looks exactly the same if the reader silently lost a fourteenth byte. The test deliberately observes acceptance. Detecting that loss would require independent framing evidence.

The tests cover a single call on exclusively borrowed ordinary memory. They do not verify the Rust implementation, an actual production framing layer, crash consistency, persistence, device behavior or provenance.

## Measured work

One [sample](sample.tsv) on a Windows x86-64 Intel Core i5-10210U used Rust 1.100.1 GNU, LLVM 23.1.5 and overflow checks. Values are **nanoseconds per presented record**, median (minimum–maximum) of twelve batch averages. The once-reviewed column omits one registration costing 16.68 (16.52–18.76) ns per artifact in its own batches. Repeated review includes that work each time.

| Slots per buffer | Payload bytes | Ordinary | Reviewed once | Reviewed each time |
|---|---:|---:|---:|---:|
| One | 0 | 7.47 (7.44–7.74) | 7.49 (7.44–7.79) | 21.02 (20.73–21.80) |
| One | 32 | 7.51 (7.44–8.72) | 7.81 (7.50–10.55) | 20.92 (20.49–24.40) |
| One | 4,064 | 139.56 (102.74–153.71) | 118.06 (103.44–142.53) | 137.10 (115.93–161.85) |
| One | 4,065 | 8.24 (8.00–11.00) | 8.24 (8.00–12.63) | 20.65 (20.11–35.76) |
| One | 12 (4,064 declared) | 8.89 (7.99–10.17) | 8.99 (7.96–12.76) | 21.11 (19.76–35.95) |
| 4,096 | 0 | 8.46 (7.96–12.94) | 9.33 (7.97–15.28) | 23.21 (22.33–39.66) |
| 4,096 | 32 | 72.83 (71.81–74.32) | 71.72 (70.72–74.93) | 89.90 (88.53–92.79) |
| 4,096 | 4,064 | 557.49 (547.09–731.83) | 556.15 (547.20–731.34) | 598.83 (553.84–744.33) |
| 4,096 | 4,065 | 8.64 (7.95–8.86) | 8.95 (8.38–9.08) | 21.14 (20.25–26.84) |
| 4,096 | 12 (4,064 declared) | 8.65 (7.95–9.48) | 8.68 (8.54–10.23) | 20.75 (20.25–21.16) |

Repeated review cost more for short and rejected records on this host. For full copies the ranges overlap substantially, including an apparent advantage for once-reviewed copies when reusing a slot. The measurements do not resolve that ordering. The [harness](measure.rs) includes barriers and loop costs. It ran on a shared desktop without CPU pinning. The optimized assembly retained the copy call on all three paths and the proof call inside the repeated-review loop. The review value occupied 32 bytes including the 24-byte borrowed proof and 8-byte layout, in addition to the 12 bytes of source. These object sizes exclude binary size, working stack and allocation overhead.

For the stated copy alone, review adds a dependency and a layout invalidation rule without improving any copy outcome. Its benefit here was detecting disagreement in a separate submitted artifact. Nothing ties that artifact to a deployed program.

## Reproduction

Use this tree and [Splendida 54c97ec6](https://github.com/KirtusJ/Splendida/tree/54c97ec61a857ef7690fcfcaf8b48d64bbbb2385) in sibling folders. Start at Emperor's root. No downloaded Rust packages or Lean installation are required.

```sh
mkdir out-record
rustc --edition=2021 -O -Dwarnings -Coverflow-checks=yes --crate-name splendida --crate-type rlib ../Splendida/src/lib.rs -o out-record/libsplendida.rlib
rustc --edition=2021 -O -Dwarnings -Coverflow-checks=yes --extern splendida=out-record/libsplendida.rlib examples/record/check.rs -o out-record/check
out-record/check
python3 -IBSO examples/record/summarize.py examples/record/sample.tsv
rustc --edition=2021 -O -Dwarnings -Coverflow-checks=yes --extern splendida=out-record/libsplendida.rlib --emit=link=out-record/measure,asm=out-record/measure.s examples/record/measure.rs
out-record/measure > out-record/local.tsv
python3 -IBSO examples/record/summarize.py out-record/local.tsv
```

[The summarizer](summarize.py) checks the grid, repetition counts, order, positive elapsed times and uniqueness of the measurements. It cannot prove that a reported time was measured. Use the local output to assess variability.
