# Verification of a compiled frame counter

[Measurements](../SCHEDULES.md) · [Rust implementation](../../followup.rs) · [Lean model](Control.lean) · [Evidence reader](compare.py) · [Emulation](processor.py)

The Rust class table beat the fastest tested register-only loop on all five workloads. Could it establish the same result on the same abstract transitions? **Yes, under additional assumptions about the linked tables and a manual reading of one compiled loop.** The counterexample to an exclusive Emperor advantage is worth preserving. Its proof uses the same Splendida definitions. A change in compiler output would require a new correspondence check.

## Compared objects

The control is the Windows x86-64 function `grouped` in the [follow-up experiment](../SCHEDULES.md#protocol), compiled by rustc 1.100.1, LLVM 23.1.5, GNU target, optimization level 3, native CPU, overflow checks enabled. The [fixture](layout.bin) contains just these contiguous slices in the order shown. It is data for replay.

| Bytes | Offset in fixture | Offset in measured PE | Location at preferred base |
|---:|---:|---:|---:|
| 110 | 0 | 0x96f0 | 0x14000a0f0 |
| 256 | 110 | 0xbad0c | 0x1400bbb0c |
| 64 | 366 | 0xbbe0c | 0x1400bcc0c |

The linked code computes the two table addresses relative to the ends of its instructions at offsets 14 and 21. File offsets and mapped addresses differ as described in the [PE format](https://learn.microsoft.com/en-us/windows/win32/debug/pe-format). The comparison script can check the slices against the original lab binary by size and digest. Rebuilding may change layout, names and identity. The public fixture suffices for all comparisons below except provenance against that private build.

## Claim and boundary

`ClassControl.edges` checks all 12 represented starting states and 256 bytes against [FT01](../spans.ft01) with [Windows SF01](../windows.sf01). The upper four bits of each selected cell contribute zero or one event. The low four bits encode the next state.

`ClassControl.literal` proves a statement about the given **model** of the saved routine. For any represented starting state, 32-bit input length, nonwrapping input interval and fixed readable table contents as specified in `Linked`, it returns the same count and state as the abstract traversal. The count occupies bits 0–31, the state bits 32–39 and the high bits are clear. The trace contains exactly one consecutive input read and two in-range table reads per iteration, in that order. Empty input produces no array reads. The count before an iteration is at most the number of bytes already consumed. Thus the carry exit at offset 76 cannot be taken, including on a maximum-length input.

| Offset | Interpretation used for the model |
|---|---|
| 0–13 | Save RSI, reserve stack space, clear the count and branch directly to packing for zero length |
| 14–31 | Form table addresses and clear the index |
| 32–60 | Read input and class, use two class bits and four previous-state bits |
| 61–85 | Read the cell, add its upper nibble, branch on carry, increment the input position and test for completion |
| 86–109 | Pack the result, restore the stack and RSI, return |

`decode` matches the complete success image by equality and associates it with a manually defined effect. That association remains an assumption. The theorem does not derive the semantics of those instructions, prove Rust compilation or certify execution on hardware. It omits prologue and epilogue effects, the loader, exception handling and concurrency. The caller owes the [Windows ABI](https://learn.microsoft.com/en-us/cpp/build/x64-calling-convention?view=msvc-170), a valid isolated stack, live inputs, immutable mappings and the Rust slice preconditions. The branch target at byte 110 is outside the sample. The proof discharges the corresponding carry case in the model.

The two extra data reads per input byte change the contract. The extra 320 bytes alone do not make the Rust routine an ER01 program. It has no ER01 certificate. The comparison leaves Emperor and Splendida acceptance rules unchanged.

## Replay

Run from this directory. The first command needs only Python. The second was tested with Unicorn 2.1.4. For the last two commands, set `SPLENDIDA` to the absolute path of [this checkout](https://github.com/KirtusJ/Splendida/tree/61cbc40a006951976e05e22328abb57ac361688b) with Lean 4.19.0.

```sh
python3 -IBSO compare.py
python3 -BO processor.py
(cd "$SPLENDIDA/proof/lean" && lake build Splendida.Cursor Splendida.Representation)
python3 -IBSO compare.py --lean "$SPLENDIDA/proof/lean"
```

* Ordinary CI compares all 3,072 transitions and rejects a one-bit identity change at each of 430 byte positions. A separate dependency calculation counts the table bits whose individual inversion can change at least one represented transition. It finds 512 of 2,048 classifier bits and 288 of 512 group bits. The distinction matters when deciding whether a replacement is byte-identical or only behaviorally equivalent.
* The optional Lean run checks the proofs and compares 579 bytes including both policy inputs. The byte comparison ties the literals to the model inputs. It adds no proof of decoding.
* The optional [Unicorn](https://www.unicorn-engine.org/) run compared 6,288 calls, including all single-byte cases, long streams and both page placements. It checks the return, nonvolatile general registers, the stack pointer, and the ordered stack and array accesses. This is evidence about those cases. It cannot cover all input lengths or validate native unwinding.

## Rechecking a different build

Three additional builds use the same sources and libraries **as one another**. The original timed binary predates a library rebuild. Its differences from A cannot be attributed to a single build flag. These are observations about code layout, with no execution or speed results for A, B or C.

The experiment used the reproduction command in the [measurement record](../MEASUREMENTS.md#reproduction), with different output paths and the [rustc options](https://doc.rust-lang.org/rustc/codegen-options/index.html) below. Each row compares the first 110 bytes from the named function against the original sample. The last column counts byte positions outside the two four-byte RIP-relative displacements.

| Build | Code generation | Changed bytes | Outside address fields |
|---|---|---:|---:|
| A | `-Copt-level=3` | 2 | 0 |
| B | `-Copt-level=3 -Ccodegen-units=1` | 4 | 0 |
| C | `-Copt-level=s` | 84 | 80 |

All three had identical classifier and group data. The [replay](layouts.py) records the windows, the mapped symbol addresses and the digests of the windows with their tables. It checks whether both address calculations resolve to the recorded targets. It also flips one bit in each displacement separately and requires refusal.

For A and B, the only edits to the proof input were the two displacements and their corresponding address definitions. Rechecking the same proof produced each updated 579-byte fixture. The original identity test still rejects both builds. For C, a code window is not a function boundary. The different control sequence is outside the model, so the script stops at a layout comparison. The proof failed to transfer. The correctness of C remains undecided.

```sh
python3 -IBSO layouts.py
python3 -IBSO layouts.py --lean "$SPLENDIDA/proof/lean"
```

On the same host, the scope was recorded at 18:29:10 UTC. An initial shell argument error prevented compilation. The three builds completed at 18:29:33. The first complete pair of updated Lean runs finished at 18:30:53. The 1 min 43 s includes extraction and the retry but excludes writing the portable replay. The test uses only the three preselected settings. It gives no estimate of how often a compiler upgrade would require a new model.

## Cost and alternatives

The measured loop already existed. On 21 December 2026 UTC, extraction began at 18:17:58. A first symbol search missed a compiler suffix. The scope was recorded at 18:20:07. Lean checked the literal theorem at 18:23:43. The slice, policy and Lean byte comparison finished at 18:25:59 and the emulation at 18:26:17. That is **8 min 19 s elapsed** through the first complete set of observations. The bit-influence comparison finished at 18:27:23. These times include automation and waits, exclude earlier policy design and the compiler benchmark, and cannot estimate person-hours.

The model reuses the formats, state semantics, traversal, slice, enumeration and packing facts. The table layout, literal interpretation, address constraints, induction and trace arguments are specific to the control. The additional builds above test this sensitivity on three samples. The results establish no labor advantage for either route.

For different questions, compare [Aeneas](https://github.com/AeneasVerif/aeneas) for Rust verification, [Alive2](https://github.com/AliveToolkit/alive2) for LLVM transformations and [Rattle's x86 model](https://github.com/anthropics/rattle/blob/main/x86-model/README.md) for machine-level semantics. These tools are reference points. No head-to-head timing of proof construction was performed.
