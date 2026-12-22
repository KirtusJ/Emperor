# Control and data bounds of the page monitor

The [published sector](../pbos.bin) is still selected by exact identity. A second check asks about its design. In a specific abstract model, can a key lead to a page access outside 7E00h–7EFFh, an invalid stack operation, or a transfer to a byte that is not an instruction boundary? Only this question is assessed here. The fixed sector is the only subject of the [boot test](../boot_test.py).

## Reproduce

Check out [Splendida 54c97ec6](https://github.com/KirtusJ/Splendida/tree/54c97ec61a857ef7690fcfcaf8b48d64bbbb2385) beside Emperor. No package download is needed. From Emperor's root, use an empty output directory and run the following with Rust. The final diagnostic uses Capstone 5.0.7 in Python. The audit executable itself only reads an image included at build time.

```sh
mkdir out-monitor
rustc --edition=2021 -O -Dwarnings -Coverflow-checks=yes --crate-name splendida --crate-type rlib ../Splendida/src/lib.rs -o out-monitor/libsplendida.rlib
rustc --edition=2021 -O -Dwarnings -Coverflow-checks=yes --extern splendida=out-monitor/libsplendida.rlib os/invariant/audit.rs -o out-monitor/audit
out-monitor/audit --survey
out-monitor/audit --details > out-monitor/states.txt
out-monitor/audit --catalog > out-monitor/catalog.txt
python -BO os/invariant/disassemble.py out-monitor/catalog.txt
```

## Model

* Entry assumes normal 16-bit real mode at linear 7C00h. Either 0000:7C00 or 07C0:0000 works for the modeled relative transfers. The [decoder](monitor.rs) requires the ten exact startup bytes, establishing DS = SS = 0, SP = 7C00h and AH = 0. It then partitions the remaining 173 bytes into instructions. No jumps back into the startup sequence are allowed.
* DS and SS must stay zero. Assume ordinary segment caches, enabled address ranges, immutable code, no exceptions and no asynchronous interference with relevant state. Software interrupts 10h and 16h must restore the active return chain, SS:SP, DS and the expected continuation. Firmware internals, hardware interrupts and boot before entry are outside the bound. The model forgets BX and AH after each service. The monitor's data values may vary arbitrarily.
* Only the two page stores and the two page loads refer to data outside the stack. This assertion concerns instructions of the monitor itself. Every such operation is one byte via DS:BX and requires BH = 7Eh. The low byte is unrestricted. The model also distinguishes BX = 7 and AH = 0Eh for the display service and AH = 0 for the keyboard. These conditions do not prove a complete firmware contract. The register model forgets the page contents. Correct output additionally depends on intact page data and live values such as DX surviving services. The code does not establish a direction flag precondition for arbitrary firmware.
* Stack entries distinguish a saved word of data from a return site. Pop requires data. A near return must use a live return site, recorded as a code offset rather than an absolute address. A near call must have both a target and a continuation on valid boundaries. The stack allows five live 16-bit words in 7BF6h–7BFFh. Real-mode software interrupt entry reserves three further words down to 7BF0h. In [four boots](Frames.md) the processor's modeled frame boundary was reached. Samples during subsequent firmware instructions went at least six bytes lower with SS still zero. The six extra bytes follow Intel's [INT definition](https://cdrdv2-public.intel.com/929353/253666-093-sdm-vol-2a.pdf#page=588).
* The rule explores both outcomes of every conditional branch, even when impossible for the real flags. It forgets exact page contents and most register values. A local violation along a modeled path need not be feasible on the processor. An unmatched encoding is outside the vocabulary. A full work buffer would leave the question unanswered.

[Splendida](https://github.com/KirtusJ/Splendida/blob/54c97ec61a857ef7690fcfcaf8b48d64bbbb2385/src/invariant.rs) discovers a finite list, then checks it from scratch. The initial state must occur, every listed state must pass inspection and every possible next state must also occur. By induction, each finite prefix remains in the set. The same local semantics are trusted in both stages. The [mathematical transfer rule](https://github.com/KirtusJ/Splendida/blob/54c97ec61a857ef7690fcfcaf8b48d64bbbb2385/proof/lean/Splendida/Invariant.lean) requires coverage of every concrete transition. There is no proof of that premise for an arbitrary x86 processor or firmware here.

## Measurements

On the original code, the search reached all 84 decoded sites after startup in 178 abstract states and 190 edges. Each of 178 separate one-state omissions failed rechecking. There are nine return sites at offsets 1B, 26, 2B, 38, 5D, 62, 97, 9B and A5 (hex). The deepest modeled software interrupt needs eight words including the frame.

### Cost of inspection

On the x86-64 Windows build the instruction partition occupied 1,098 bytes and the 768-state search buffer 9,984 bytes. Its 178 used entries occupied 2,314 bytes. These are Rust object sizes for this build, excluding call frames, diagnostics, the executable and any proof tools. Checking this list takes 178 inspections and 191 linear membership queries. These structures sit on the receiver. They are considerably larger than the 183 bytes under examination. Exact file comparison remains the economical check for the single known image. The analysis addresses a different question about its behavior and about changes.

### Alternatives

[The survey](audit.rs) changed each code byte in turn to every other byte, without executing a changed image. Each cell below counts a distinct single-byte substitution by the first reported result. Rust 1.100.1 on Windows was used with overflow checks. No search reached the 768-state capacity.

| Classification | Count |
|---|---:|
| Closed in the model | 7,535 |
| Entry mismatch | 2,550 |
| Outside the remaining decoder grammar | 26,299 |
| Invalid target | 7,568 |
| Service precondition | 1,062 |
| Page read or write precondition | 661 or 582 respectively |
| Excess depth, bad pop or bad return | 34, 232 or 142 respectively |
| Total | 46,665 |

Ten rejected alternatives zero the same registers using the reversed XOR encoding or a subtraction from self. The modeled bound does not depend on the flags that differ. Consequently, rejection of every different sector is useful for identity and overly restrictive for a footprint claim. The full number of behaviorally safe substitutions is unknown.

[The disassembly check](disassemble.py) decoded all 7,457 distinct post-entry instruction byte strings from 17,817 fully parsed images including the original. It compared lengths, selected effects and relative displacements with the [Capstone](https://www.capstone-engine.org/) decoder in 16-bit mode. Reconstruction using this vocabulary counted 1,496,599 instruction occurrences. Three false descriptions were rejected. This cross-check includes unreachable sites. It does not establish completeness of the vocabulary, instruction semantics or the fidelity of execution.

## What an accepted invariant misses

A change at 12h from conditional to unconditional jump can clear the page forever. At 11h, replacing INC BL with INC AL leaves the branch conditional, exits after 256 iterations and clears only cell zero. Both changes pass the bound. An earlier prediction that the latter change would never finish was mistaken. AL starts at zero and wraps. The [original machine contract](../PLAN.md) still requires a working, initialized monitor.

## Optional proof and initialization test

The [literal inputs](Instance.lean) record the first 183 bytes and the 178 abstract states. [The binding test](bind.py) compares them with the fixed sector and Rust output. It rejects a modified sector, a modified witness and a modified literal. Use a reviewed Lean source tree. The binding test checks the numeric data, without authenticating the files around it.

Three local lemmas in [Monitor.lean](Monitor.lean) hold independently of the candidate. `fetchBytes` bounds every natural number consumed as an instruction byte. `validSuccessor` checks the destination and stack depth of every successor. `savedSite` requires a valid continuation before entering a callee, including a callee that never returns. Both Lean and the [Rust audit](audit.rs) reject a call to itself at the end of a synthetic instruction table. Its destination is valid and its return address falls past the end.

[Monitor.lean](Monitor.lean) reconstructs a linear instruction partition, decodes the code afresh and uses the mathematical invariant rule to check the listed states. Its narrower decoder applies to this image. The conclusion covers arbitrary lengths of paths in its model. A second theorem checks that each listed state is the initial state or a successor of an already justified state. Consequently the set is exact for the abstract relation. Closure and single-entry deletions alone would not give that converse. The peak theorem identifies an actually reachable **abstract** state at offset B3h, with stack tags 01 97 01 A5 01 in push order. The numbers other than 01 are return offsets. Its demand, including the interrupt, is 16 bytes. It bounds the control offset and the modeled stack demand. For the page address theorem, a concrete BX must realize the asserted high-byte fact. The two altered page selectors in the Lean tests are outside this narrower decoder. The Rust decoder also tests their effect on a later access. The proof does not validate the Rust implementation, show that every machine step is simulated, or establish BIOS behavior.

[Startup.lean](Startup.lean) handles the clearing loop separately, including its exact zero flag. It establishes 256 ordered stores and a zero at every page offset after this prefix, for an arbitrary initial page under the prefix model. This is a bounded termination statement for the first 20 bytes. It assumes no changes to live registers and flags by intervening interrupts, including BL and the zero flag between the increment and conditional branch. The [STI rule](https://cdrdv2-public.intel.com/782156/325383-sdm-vol-2abcd.pdf#page=1396) cannot be used to infer exclusion of interrupts across the clearing loop. This separate calculation is about cell indices. It does not establish a joint hardware simulation or constrain later firmware writes. A limit result in a modified example is bounded noncompletion. Confinement alone does not imply eventual return to a prompt.

[Interrupts.lean](Interrupts.lean) treats an asynchronous interruption **between** monitor steps as a pause that preserves the modeled state. At each such boundary at most five saved words are live. If all outstanding interrupt frames and handler activity together hold at most `h` additional bytes on this stack, the exact peak in this abstract model is `max(16, 10 + h)`. A single six-byte frame fits. A handler that saves another word can already exceed 16. The model allows a pause at every boundary, including ones a processor might exclude. It supplies neither a value of `h` nor a proof of transparency. It charges synchronous instructions as in the original model. Interrupts inside firmware, firmware's own pushes and stack switches still require separate accounting. See the [firmware traces](Frames.md).

[The Unicorn test](startup.py) checks the first 20 bytes under both conventional entry aliases, first with a zero page and then with A5h in every cell. It stops before the first service call. The original and four fixed adverse cases matched predicted store histories and contents across 20 trials. With INC AL, inspecting only the final contents of a previously zero page hid all 255 untouched cells. Recording addresses or starting with A5h exposed them.

Use Lean 4.19.0 and the same source pair and output directory as above. Run from Emperor's root. The artifact check uses only the Python standard library. The prefix emulator test used Unicorn 2.1.4.

```sh
python -IBSO os/invariant/bind.py out-monitor/states.txt
python -BO os/invariant/startup.py
python -BO os/invariant/trace_steps.py out-monitor/states.txt
export LEAN_PATH="$PWD/out-monitor"
mkdir -p "$LEAN_PATH/Splendida"
(cd ../Splendida/proof/lean && lean -o "$LEAN_PATH/Splendida/Invariant.olean" Splendida/Invariant.lean)
cd os/invariant
lean -o "$LEAN_PATH/Instance.olean" Instance.lean
lean -j 1 -s 64000 Startup.lean
lean -j 1 -s 64000 -o "$LEAN_PATH/Monitor.olean" Monitor.lean
lean -j 1 -s 64000 Interrupts.lean
```

Lean checked the concrete tests by kernel reduction. The theorem on ordered stores reported no axioms. The printed dependencies of `zeroed`, `closed`, `actual`, `peak`, `bounds` and `page` were `propext` and `Quot.sound`. The replay is optional. It is much heavier than the Rust computation and the 512-byte subject.

## Trace comparison

The [trace test](trace_steps.py) follows the Rust graph during execution of the unmodified sector using the [firmware stubs](../emulate.py). The stream includes all key bytes, writes, page wrap, reads and checksums. After the five startup instructions, each dispatch must match one permitted successor. The test inspects offset, segment selectors, known BX and AH facts, stack depth and all live return words relative to the entry alias. Saved data words carry no value claim. Stubs consume the service rather than executing a firmware handler or pushing a frame. The [frame observations](Frames.md) use a separate test in QEMU.

Each conventional entry alias exercised 31,068 post-entry dispatches, all 178 abstract states and all 190 edges. Five altered descriptions failed on the original bytes. These checks compare sampled steps with the graph. Even exercising every abstract edge cannot prove that all concrete register values and flags are covered or that every path in the graph can happen.

No sector, including a modified sector that passes these bounds, acquires permission to run from this result.
