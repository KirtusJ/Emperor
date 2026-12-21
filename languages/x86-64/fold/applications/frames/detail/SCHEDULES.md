# Scheduling a byte update

[Verification of the Rust class table](control/README.md) · [All 1,040 observations](schedules.csv) · [Build](MEASUREMENTS.md#reproduction) · [Inputs and Rust controls](../followup.rs) · [Source reader](README.md)

The [first comparison](MEASUREMENTS.md) identified a 104-byte loop that preserves all twelve detailed states. This second experiment holds that contract fixed. The best tested native schedule saved about 36% of the traversal time on long inputs relative to the 104-byte reference. An ordinary Rust byte-class table still finished sooner on every input here. These measurements concern the scan alone.

## Programs

* **Detail**, 104 bytes in the loop. This is the [reader's detailed function](windows.bin).
* **Mask**, 96 bytes. For the flag case, form an all-ones byte and OR it into the working state in place of selecting a special value by two XORs and a mask. The resulting 255 is a temporary. It fails the unsigned test against eight and selects slot seven in the register lookup. Slot seven maps to one, the new-span state. All accepted entry states still have their original meaning.
* **Independent**, 99 bytes. Insert `45 89 C3` to set the full scratch register from the current input before setting its low byte from the comparison. At this point the input lane has already been transformed and does not depend on the previous state. The low byte is about to be overwritten. Its upper bytes are zero.
* **Dependent**, 99 bytes. Instead insert `45 89 D3` to set the scratch register from the working state. It gives the same mathematical result. Check the exact one-byte difference in [System V independent](independent-sysv.bin) and [dependent](dependent-sysv.bin) or [Windows independent](independent-windows.bin) and [dependent](dependent-windows.bin).

All four use [the same transition table](spans.ft01) and the same per-ABI representation. Each image needs its own check. The new schedules fit the existing type and semantics rules. The same-length control matters because a full-width write can change a processor dependency even when a later write discards its low byte. This is a test of the change in a particular loop. Instruction-level conclusions would need separate measurement, for example the approach in [Abel and Reineke](https://www.uops.info/paper.html).

## Protocol

The exploratory comparison tried Mask and Independent with and without an extra copy before another comparison. The follow-up froze Independent before testing it against the equal-size control and two additional Rust implementations on new inputs. The performance target was a median paired speed ratio above 1.05 against Detail at every long-input placement, with lower decile above one. One faster Rust implementation in any category defeats a claim of general advantage.

The machine and timing boundaries are the same as in the [first study](MEASUREMENTS.md#measurements). Two warm-up rounds precede thirteen rounds of interleaved comparisons. The native placements put the read at offsets 0, 12 and 22 modulo 64. The Rust controls use compiler-selected placements. All entries consume the same sequence of chunks. The reference checks every chunk before timing and compares the full count and raw carry after each timed traversal.

The first two streams wrap 7,400 repeated binary programs and policies in **synthetic** frames. The generator appends the 16-bit check sequence using [RFC 1662 Appendix C.2](https://www.rfc-editor.org/rfc/rfc1662.html#appendix-C.2), checks residue `f0b8` and escapes only flag and escape bytes. The expanded case surrounds each payload byte with those two values before encoding. The header is a fixture. Neither input is captured traffic or a claim about a working link. Uniform and delimiter-heavy inputs have fresh deterministic data. The first four inputs use chunks up to 8,191 bytes. Tiny uses 100,000 chunks of 1–16 bytes.

The additional Rust controls use a 4,096-byte state-by-byte table and a 320-byte combination of a classifier and a state-by-class table. Grouping equivalent inputs is standard [DFA practice](https://docs.rs/regex-automata/latest/regex_automata/dfa/dense/struct.Config.html#method.byte_classes). Those extra reads are outside the ER01 contract. Direct and Bits use ordinary branches and masks, respectively. All four are compiled non-inlined functions at the same ABI.

## Results

Median ns per byte. Ranges are over the three native placements.

| Input | Detail | Mask | Dependent | Independent | Rust direct | Bits | Dense | Class |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| Artifact | 3.849–3.858 | 3.611–3.656 | 2.798–2.814 | 2.428–2.442 | 1.028 | 2.971 | 2.224 | 2.003 |
| Escaped | 3.862–3.880 | 3.605–3.704 | 2.831–2.857 | 2.465–2.475 | 1.263 | 2.996 | 2.263 | 2.027 |
| Uniform | 3.839–3.844 | 3.592–3.661 | 2.807–2.820 | 2.451–2.463 | 1.050 | 2.964 | 2.231 | 2.018 |
| Delimiters | 3.840–3.849 | 3.574–3.659 | 2.806–2.817 | 2.438–2.452 | 5.603 | 2.981 | 2.238 | 2.001 |
| Tiny | 3.984–4.027 | 3.707–3.789 | 3.075–3.258 | 2.897–3.118 | 1.935 | 3.364 | 2.393 | 2.170 |

For the twelve long-input comparisons the median paired Detail/Independent ratio ranged from 1.557 to 1.585. The smallest lower decile was 1.437. The paired Dependent/Independent ratio ranged from 1.139 to 1.157. For tiny calls one placement gave a lower decile of 0.984 for the latter contrast. That effect is less stable. Deciles use linear interpolation over the sorted samples including both endpoints. No significance or cross-machine inference follows.

After [building the benchmark](MEASUREMENTS.md#reproduction), run

```sh
"$out/compare" --followup > "$out/schedules.csv"
python3 -IBSO report.py --followup "$out/schedules.csv"
python3 -IBSO report.py --followup detail/schedules.csv
```
