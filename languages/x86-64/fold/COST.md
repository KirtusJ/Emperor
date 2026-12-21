# What changes when a new byte reader arrives?

[Measurement plan](MEASUREMENT.md) · [Frozen scope](STUDY.md) · [Types](SPEC.md) · [Return to the profiles](README.md)

The reusable unit is a **bounded byte traversal**. It carries finite state and emits at most one event per byte. The checker can accept an unfamiliar reader without a new instruction rule if the reader fits both the effect budget and a supported representation. The work still includes specifying the question, finding an encoding and showing why the table answers that question.

## Engineering costs

Observed wall intervals on 21 December 2026. They include automation, waits and overlapping work. They are neither additive nor estimates of human labor. Start and endpoints vary by study. A new platform, external review, CI and continued maintenance would cost more. There was no randomized comparison between teams.

| Question | Reused | New work | Measured interval |
|---|---|---|---|
| Can a task selected after freezing the checker fit EF01? | Type rules, transitions, search, induction and both calling conventions | [Partial blocks](applications/blocks/RESULTS.md), two byte images, policy, certificates, application theorem and harness | 34 min 26 s for initial infrastructure. From selection, 6 min 49 s to first acceptance and 16 min 14 s to reproduction |
| What if the original instruction budget is unsuitable? | Call signature and traversal | [UTF-8](applications/utf8/README.md), register operations, new envelope, proof obligations | 21 min 06 s from timed implementation to the profile commits. Earlier design work excluded |
| Does a second application fit the new register rules? | ER01 and both verifiers | [Mail inventory](applications/mbox/README.md), task-specific state encoding, table and oracle | 2 min 19 s to both corrected images, 4 min 25 s through linked checks |
| Can the machine code stay fixed when policy changes? | Packed loops, existing checks | [Source whitespace](packed/whitespace/README.md), two policies and a correction to the intended meaning | After 16 min 28 s of preparation, 58 s to first acceptance, 2 min 21 s through the Git comparison, 8 min 20 s through the return-value theorem |
| Can a faster conventional implementation use the same policy? | Splendida formats, abstract states, fold, slice and packing facts | [Rust control](applications/frames/detail/control/README.md), one linked image, two tables, address and carry arguments | 8 min 19 s from first extraction through proof and emulated traces. The benchmark and policy already existed |

Two costs are easy to miss. The blocks program used 113 of 114 available body bytes. The mail program used 188 of 192, and a first well-typed attempt failed the behavioral test. Headroom and correctness are separate constraints.

## What the evidence buys

1. **Admission.** The static rules restrict value domains, initialization, loop structure and permitted reads. They make no judgment about the desired meaning of a byte. A valid program can count the wrong events.
2. **Correspondence.** Splendida can test the represented transitions against a supplied table for every input byte and every represented state. This supports [transfer between readers](applications/blocks/specialization/STREAM.md). A shared count alone cannot identify the next state.
3. **Interpretation.** The application still needs an argument connecting its specification to the data. The two source policies agree on rejection of completed lines and can disagree by an unbounded count. The [JSON member counter](applications/members/README.md) assumes valid input. Neither question is settled by a type check.
4. **Execution.** A deployment still owes byte identity, the calling convention, valid memory and a trusted mapping from instructions to effects. Finite emulator tests, a theorem about one model and a standalone implementation have different scopes. No general Rust-to-Lean refinement theorem is claimed.

## Choosing an implementation

* Prefer a plain Rust loop when it answers the question directly and the review is at source level. The first EF01 scan lost all 99 measured pairs. The register-only UTF-8 scanner lost all 60 comparisons with the transition matrix. In [five framing workloads](applications/frames/detail/SCHEDULES.md) a 320-byte Rust table also beat the best tested register-only schedule.
* Consider Emperor when the deliverable must include bounded effects and independently checkable evidence for the **specific byte image**. Use table-driven readers when many policies share one implementation. Recheck changed tables. Storage and extra reads matter.
* When independent replay dominates, [indexed checking](applications/members/STUDY.md) reduced median time from 4.375 to 1.356 seconds on a repeated 256 MiB corpus, including index setup. It lost all 20 pairs on the 64-byte prefix. Both paths call the same native function.

For a concrete maintenance check, [three additional compiled layouts](applications/frames/detail/control/README.md#rechecking-a-different-build) required two sets of address updates and left one instruction sequence outside the model. These counts apply only to the three selected settings.

The economic question remains open. A fair next comparison would freeze both toolchains, let a third party select tasks without seeing either budget, require equal evidence for changes to both code and data, and count refusals, operator time and maintenance across independent rebuilds. The observed reuse establishes feasibility for several readers. It cannot establish a general cost or performance lead.
