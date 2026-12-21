# Which properties survive a change of context?

## Question and scope

Can a receiver distinguish a correct piece of code from a correct use of the code? The starting points are [Emperor 5c1afeff](https://github.com/KirtusJ/Emperor/tree/5c1afeff8b60e3f46d7ea28cad057acdcb717f1f) and [Splendida dcbddaef](https://github.com/KirtusJ/Splendida/tree/dcbddaefb57a240e89321537643595597ac0b204). The following experiments have separate acceptance criteria. No positive result authorizes running a submitted file. All experiments are local, inspect inert input or use fixed reviewed controls in disposable virtual machines. No physical disk or deployment is part of the work.

### Control flow of the boot monitor

The [receiver](../os/PLAN.md) already requires an exact sector. A digest cannot answer the additional question about the design shared by both author and receiver. Can every input prefix leave the monitor's own data accesses inside a single 256-byte page and its active stack, with control confined to the code except at specified firmware calls?

* Start with the 183 code bytes of [the published image](../os/pbos.bin) and a declared 16-bit execution context. Derive instruction boundaries and transfer targets from bytes. Explain every abstract state component, the startup interval and the firmware assumptions. Distinguish monitor stores, software interrupt frames and the actions of the firmware itself.
* Compare an independently reasoned invariant with mechanical closure over successor states. Cover both sides of conditional branches, nested calls, saved data, returns, memory reads and writes, including an assumption about a preserved return frame. A single omitted successor can invalidate an invariant.
* The high-byte edits at offsets 47h and 55h in [the emulator controls](../os/emulate.py) must fail for the right reasons. Challenge the stack, branch targets, instruction boundaries, initial state, and the checker itself. A change to harmless data or a different in-range computation need not violate the property. The exact-sector rule must still detect it.
* Compare at least one actual execution trace with the proposed bound. Observation cannot substitute for induction. If a small analysis can infer the invariant, avoid making authors supply it. Record the cost and trusted assumptions of the new analysis, including when it adds less than direct inspection.

### Calling a threshold function

The [existing processor test](../languages/x86-64/processor.md) varied upper register bits. Its return-value checks leave other registers and the caller's stack largely unobserved. For fixed statically incorporated test bodies, require a control that returns the right number while altering a preserved register and one that alters a memory byte outside the ordinary return-address write. Compare the whole designated observation, including the argument register, upper result bits, return target and stack position. A register the host ABI allows a callee to change can still be protected by the [language contract](../languages/x86-64/README.md).

### Applying a threshold to data

Choose an independently specified consumer before choosing the immediate. Compare a conventional checked implementation, the byte predicate, and a decision including the caller. Check inclusive versus strict bounds, units, integer width and reserved space. Require a case with a successful body proof and a wrong application decision. Keep a proof of a predicate, evidence about its invocation, and actual authority over data separate. Do not claim a productivity or assurance advantage on the basis of constructed cases.

### Systems comparison

Try a small freestanding Rust consumer of evidence only if its decisions can be distinguished from the effects of the loader, parser, device and test driver. Keep the 16-bit monitor, the 64-bit instruction experiment and any freestanding checker independently reproducible. A machine running a proof checker does not thereby have a verified kernel. Prefer an ordinary hosted test for questions it can answer just as well.

## Basis for review

[Proof-carrying code](https://homes.cs.washington.edu/~mernst/teaching/6.893/readings/necula-popl97.pdf) distinguishes the receiver's policy from evidence supplied by a producer. [Foundational proof checkers](https://www.cs.princeton.edu/~appel/papers/checker.pdf) motivate measuring the trusted part even when witnesses are small. [seL4's explicit assumptions](https://www.sel4.systems/Verification/assumptions.html) motivate treating hardware and boot separately. These are precedents for questions, without a claim of comparable guarantees.

The instruction references are Intel’s [volume 2A](https://cdrdv2-public.intel.com/929353/253666-093-sdm-vol-2a.pdf) and [volume 2B](https://cdrdv2-public.intel.com/929354/253667-093-sdm-vol-2b.pdf), revision 093. In particular, a 16-bit real-mode software interrupt pushes a six-byte frame. A hook that emulates a BIOS result without those pushes cannot measure the deepest interrupt frame. A comparison sets flags from subtraction, with the short immediate sign-extended. Subtraction with borrow reads the incoming carry. Requiring only a low-byte result would miss errors in other bits.

This focused [review](README.md) was commissioned directly. The parent question links separate checks of the mathematics, engineering, observations and delivery. The relevant [editions](specifications.sha256) are available for lookup. External sources are inspected for specific claims. Tests require executed logs, actual inputs, expected failures and readback. A partner's proposal is reasoning until checked. Provider internals and any unrecorded actions remain unknown. Shared tools, assumptions and inputs count once. Refresh at a substantive change, a handoff, a conflicting observation or a proposed publication. Record failures, scope changes and unresolved comparisons with the corresponding result.
