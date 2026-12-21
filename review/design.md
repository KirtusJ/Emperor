# What must survive a handoff?

The owner wants an author to be able to comment on binary work in binary and still have each reader know which occurrence is a comment. The aim extends to human review and collaboration among machines. A new language is optional. A well-identified artifact with disciplined consumers is the smallest candidate worth considering.

## One handoff, three readers

An author submits a fixed-point interval, a specification for how to interpret the scale, a calculation, a comparison log and a binary note illustrating an earlier error. The note might be a byte-for-byte copy of a valid input. It could also be a serialized explanation that a person cannot inspect unaided.

| Reader | Legitimate question | Misleading shortcut |
|---|---|---|
| Researcher | What is being asserted, under which assumptions, and what changed? | An adjacent successful proof covers the entire display. |
| Machine collaborator | Which inputs can I use for this task and which changes can I propose? | Every field I can read is an instruction. |
| Build or proof tool | Which exact inputs has the caller admitted to this action? | A filename, a digest or an author's label confers authority. |

A role describes an **occurrence**. It cannot always be recovered from its bytes. A codec describes how to interpret those bytes. A policy outside the submission determines what each reader is allowed to consume. Evidence is relevant to a particular proposition under particular assumptions. Collapsing any two of these is a possible source of error.

## A concrete failure

Consider the integer interval [1, 2]. At scale 2⁻⁵⁷ it contains 2⁻⁵⁷. At scale 2⁻⁵⁶ it does not. In both cases the integers are ordered. A proof of ordering survives unchanged. The interpretation as an enclosure of the same physical value does not follow from that proof. If the only mention of scale was in a note, a perfectly implemented comment filter may hide precisely the fact that a reader needed.

This example is constructed. The scale comes from a research workflow that used 57 fractional bits, wide products, separate case data and a high-precision reference. A second workflow reused rational coefficients and varied threshold conditions. Both motivate the question. Neither establishes a bottleneck in the original builds.

## Decisions still open

1. **Envelope or manifest.** A self-identifying file may reduce accidental handling by unaware tools. A strictly validated manifest can already associate ordinary files with roles and claims. A single bundle has to show an additional benefit on equal consumer assumptions. An extension alone is insufficient.
2. **Inertness.** Compare two well-formed projects differing only in note contents. A computation with no permitted dependency on that note should see identical inputs. The exact project identity, a review of its explanation, or a decision based on that review may change. A malformed envelope may still be rejected.
3. **Meaning under change.** A sound old result can cease to justify a new use. Preserve the historical result, identify the missing implication, and distinguish a new proof obligation from a stale build. The boundary of the required checking environment is open.
4. **Collaboration.** A projection for a machine that omits all notes can protect the call boundary while losing the author's intent. A human view that exposes everything can imply approval by proximity. Decide which information must become a formal requirement, how a reviewer promotes it and how to prevent silent promotion by an author.
5. **Performance.** Varying a coefficient within the assumptions of a general theorem might need only a side-condition check. Varying the guard could change the theorem itself. Compare both to simply calling an existing Rust library with data. A speed claim requires charging the same work on both sides.

## Rival designs

- Keep ordinary files with a checked manifest, a reader and existing build tools.
- Define a restrictive profile of an existing container with distinct data, annotation and evidence channels.
- Define a dedicated binary envelope if the first two designs fail for a reason independent of their implementations.
- Keep the protocol and add a narrow computational language only if existing operations and verification tools cannot represent an important use.

The protocol has no power over software that ignores it. A self-identifying file can help a cooperating reader reject confusion. It cannot make arbitrary extraction safe, establish the truth of a comment or prevent a privileged user from repurposing bytes.
