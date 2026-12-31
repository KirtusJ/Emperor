# Research and experiments

[Review method](README.md) · [Decisions by baseline](baselines.md) · [Protocol](../protocol/README.md)

## Working practices

- [Needs and disagreements](design.md) distinguishes preferences from observations about existing software.
- [Existing software](grounding.md) compares script execution, process status and evidence at system boundaries.
- [Three decisions in scripting](decisions.md) follows a regression, a Python proposal and a published image.
- [An interrupted calculation](handoff.md) examines indistinguishable histories and uncertain external effects.
- [Studies of software work](studies.md) discusses what users and agents do with guidance.
- [Quantities and calculation environments](quantities.md) examines population, precision and units.
- [Source access](network.md) describes guest networking and the limits of the observations.
- [Maintenance](maintenance.md) records the evidence needed to continue a review.

## Construction

- [Alpha experiment](experiment.md) sets the comparison with standard tools. [Inventory evidence](https://github.com/KirtusJ/Emperor/tree/4ef618ca0cabf5a01e177d0f4ffd23f09a631f2b/review/controls) preserves the separate trial implementation, BagIt comparison and measurements.
- [Binary continuation](https://github.com/KirtusJ/Emperor/blob/4ef618ca0cabf5a01e177d0f4ffd23f09a631f2b/review/continuation.md) records what recipients could do with bare bytes, prose, mirrored notes and a reader report.
- [Review of the external pilot](pilot.md) reconstructs decisions and the field-preservation counterexample.
- [Native review plan](instructions.md) sets the policies before author submissions. [Results](../native/README.md) keep the exact revision separate from equivalent behavior.
- [Monitor plan](../os/PLAN.md) and [memory evidence](../os/TRACE.md) retain the unsuccessful comparison and its investigation.
- [Monitor closure](../os/invariant/README.md) records the abstract machine and its assumptions. [Firmware pairs](../os/Firmware.md) compare observed boot behavior and [the query experiment](../os/query/README.md) measures what changed when code moved.
- [Binary assembly study](../languages/x86-64/README.md) gives the complete profile and distinguishes the host from the target.
- [Proof boundaries](proof.md) describes what the desktop can rely on and how the first language compares with existing work.

## Verification and adoption

- [Instruction and processor boundaries](proof-boundaries.md) separates arithmetic claims from their use by callers. The [register and memory experiment](../languages/x86-64/two-abi/processor/README.md) includes a write that final snapshots miss.
- [Audit before building further](audit/README.md) runs what the receivers accept on the processor, corrects one promise of [programs in cells](../languages/x86-64/cells/README.md) and lists refusals without a test.
- [Compiler corpus](../languages/x86-64/two-abi/census/README.md) counts missing coverage, duplicate outputs and least witnesses across both argument registers. It includes an optional per-judgment proof replay.
- [Static traversal types](../languages/x86-64/fold/SPEC.md) restrict register use and accumulation. [Reusable verification](../languages/x86-64/fold/applications/blocks/RESULTS.md) measures the cost of applying the frozen rules to a new four-state task.
- [Interrupt frames](../os/invariant/Frames.md) specifies what the boot monitor and an interrupt handler must each preserve.
