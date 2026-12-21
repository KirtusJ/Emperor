# Comparing unexecuted function bodies

This secondary measurement reuses the [compiler census](PLAN.md) without changing a single cell. No candidate from a compiler, file or user is executed. The reader already knows the intended predicate and calling convention. The question is whether different byte strings can be identified as implementations of the same predicate, and whether a one-unit change produces an exact distinguishing input.

## Before measuring

Use the original 432 cells. Retain the separate signed controls. For every cell require support for the complete measured extent, no pending code relocation, the intended register, and agreement with the source predicate. No agreement credit is available to an unmeasurable, unsupported or failed cell. Give the count for each exclusion. Keep the two constant predicates beside the others, but exclude `x < 0` from the pair exercise since no allowed inclusive bound denotes false.

Group source descriptions by **argument convention and inclusive limit**, merging syntactically different descriptions of the same set. Form unordered pairs of distinct cells within a group and across groups of the same convention whose limits differ by exactly one. Include all tools and optimization levels. In particular, the two System V targets can occur in a pair even though their names and build environments differ. They share only the projection stipulated in the [contract](SPEC.md). The cells are not independent trials.

1. Count the full pair denominator first, before checking either member. Report pairs with both bodies supported and correct, separately for equal and neighboring limits. An exact byte comparator can report equal or different whenever both extents are available. On supported pairs, count how often those bytes differ.
2. For each supported pair, ask whether each member implements the other member's predicate. Equal limits require acceptance both ways. For adjacent limits `k` and `k + 1`, require a least witness of `k + 1` in each direction with opposite Boolean values. Report any discrepancy before extending the profile. If no pairs survive, the experiment says nothing about discrimination.
3. Check agreement with a reference made solely from the two source limits. They differ at exactly one input when adjacent. Running boundary probes on a small set of reviewed controls is a separate comparator. It does not measure the compiler output, implementation time or performance of executing either member. A direct comparison of known source limits is cheaper whenever the link from source to object is already trusted.

The test can demonstrate information beyond byte equality for these inputs. It cannot show that a recipient needs a new code transport or should execute an unfamiliar function. Low coverage counts against using the language to describe ordinary compiler output. Do not add a spelling in response to this census.

## Checking the projection

The optional Lean model will take a single instruction step at a time, with an argument register chosen by the receiver. The emitted program bytes must account for all four instructions. A second question is whether the same step rules can describe the effects of evidence **outside** the profile.

Use the following controls without adding them to the accepted language. Remove the accumulator clear, omit the final negation, exchange the two conditions at the comparison immediate itself, test sign extension of 80h at input 256, read the wrong argument register with distinct inputs, and clear an additional register even though the output remains correct. For the condition exchange, equality at the immediate is decisive. This is the policy limit for an inclusive spelling and one above it for an equivalent strict spelling.

A successful step proof is conditional on its decoding, operation meanings and normal memory model. In particular, an instruction subset with no ordinary data stores cannot justify a theorem about a broader processor that includes stores. These controls probe what the model distinguishes. They do not certify a processor or a Rust executable.
