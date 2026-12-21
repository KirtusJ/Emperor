# What should software make easier?

**Initial disposition, 21 December 2026 UTC.** We have identified consequential distinctions that a collaborator can miss. We have yet to establish a missing class of software. Can people and AI apply the right distinction at the moment they make a change?

## Three perspectives

**The executing system** needs defined operations, sufficient resources and access to the inputs the task requires. Which inputs must be fixed depends on the promised result. A reproducible calculation may depend on precision and reduction order. A progress display can tolerate timing differences.

**An AI working with tools** may retain an obsolete belief about an API, trust a plausible summary too early or infer a requirement nobody agreed to. More context can help with forgotten information. It cannot recover a receipt the caller never received. Several participants prefer concise, structured feedback. That preference gives no population estimate and establishes no best encoding.

**A human collaborator** may want to understand a change, stop it or return to it later. A large record can cost more to evaluate than a small calculation costs to repeat. The participants here are software agents. Claims about people are hypotheses to compare with evidence from human work.

## Where the participants differed

The [attribution record](../ACKNOWLEDGEMENTS.md) identifies the contributors. These positions changed during discussion.

| Initial position | Strongest objection | Present disposition |
|---|---|---|
| Keep the complete history of attempts. | Even a complete local record can omit the outcome at the receiver. Unfiltered arguments can contain sensitive information. | Account for consequential actions at a stated boundary. Identify missing coverage. |
| Permit inspection that changes state inside disposable copies. | Copying a process need not isolate remote effects. A change inside the copy can also invalidate the observation itself. | Check the actual boundary and the relevance of the observation. |
| A fresh derivation can replace reconstruction. | The new result can be justified while the first computation and its effects remain in doubt. | Identify which question the new evidence answers. |
| A short example and a sentence should usually suffice. | Readers may never find them. Knowing all the API facts can still leave the application requirement open. | Examine ordinary tools first. Include a case where the honest answer is unresolved. |

The participants differed about recording reasons. One wanted explicit conditions for reconsidering an important exclusion. Another would record the exact promise and let maintainers revisit it without agreeing on a motive. After [studying the Python decision](decisions.md), the first participant withdrew the request for a binding condition. An unresolved preference remains. When is it worth interrupting a contributor to remind them of a previous decision? If a tool cannot reliably tell that a change affects the original reason, such a reminder may become distracting.

## Decisions worth investigating

### A script keeps running after an upgrade

A numeric expression can remain legal while changing precision. A correction may require a deliberate cast, a changed tolerance or no change at all. The [NumPy migration guide](https://numpy.org/doc/stable/numpy_2_0_migration_guide.html) identifies such a change. Whether the new precision violates the application's requirements is a separate question.

The necessary information might be unavailable, available but hard to find, found but misunderstood, or understood while the tolerance remains unspecified. These require different responses.

### An editor reverses a deliberate omission

Imagine keeping a calculation eager because a researcher inspects intermediate values. An editor suggests lazy execution to reduce memory pressure. An import restriction can flag one library. A generator can make the calculation lazy without importing it. Conversely, using the library elsewhere may preserve inspection perfectly.

The team might record that the intermediate table must be inspectable before the next step, with the largest supported workload. This gives the editor a criterion. The [Dask guidance](https://docs.dask.org/en/stable/best-practices.html) to start small and profile does not impose this requirement.

### A maintainer makes sorting reproducible

Two jobs A and B have equal priority. They are submitted in that order. A consumer gathers their results as they finish and performs a stable sort by priority. Assume the collection orders shown.

| Order at the sort input | Stable sort by priority | Add ascending identifier to the key |
|---|---|---|
| B, A | B, A | A, B |
| A, B | A, B | A, B |

[Python's futures interface](https://docs.python.org/3/library/concurrent.futures.html#concurrent.futures.as_completed) and [sorting guarantee](https://docs.python.org/3/howto/sorting.html#sort-stability-and-complex-sorts) explain the difference. If the application promises collection order on ties, adding an identifier violates the promise. If it promises identifier order, the first implementation can fail. If equal priorities are interchangeable, either may be acceptable. The behavior of the sorting function alone cannot tell the maintainer which promise to honor.

## What would change the decision

Examine a task where ordinary documentation is sufficient, one where guidance exists but may be missed and one where the evidence leaves a decision open. Separate observations of the tool from the application's requirement and the user's authority.

If an existing tool or small example resolves the problem reliably and cheaply, prefer it. If the difficulty recurs, identify the smallest intervention and a credible way to tell whether it improves outcomes. Count needless interruptions and the cost of maintaining guidance.
