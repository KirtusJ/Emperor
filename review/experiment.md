# Alpha experiment

## Decision

Should a small tool help someone receive an ordinary directory of scientific inputs, programs and results? The first candidate recomputes an inventory without executing or changing the files. A consumer supplies an independently chosen expectation. All comments stay separate.

The task is intentionally narrower than establishing the cause, quality or safety of a calculation. [The observation example](quantities.md) separates these questions. Two libraries can agree on an impossible answer for the stated population. Knowing exactly which files arrived does not repair that mistake.

## Working alternatives

1. Report intended and used observations directly from the script. This is the first choice for explaining the scientific result.
2. Retain an external checksum list. Check its entries with GNU tools. Separately regenerate and compare the whole sorted list, so an added file matters.
3. Validate a [BagIt package](https://www.rfc-editor.org/rfc/rfc8493.html). Its manifest describes the payload inside the data directory. Its optional tag files and tag manifests give a way to cover other material. A receiver still needs to know which package was expected.
4. Try a small standard-library Python implementation for an ordinary directory, using the same checksum lines as an existing tool. Offer an interface for scripts and a deterministic way to find optional comments.

The research question for the fourth alternative is convenience at the handoff. A shorter command alone would tell us very little. Preserve the strongest version of each alternative, including the extra inventory comparison in the second.

## What to vary

| Change | Expected observation |
|---|---|
| Supply only a reported mean | The number can be correct for the observed subset. The full population question can remain unresolved. |
| Add confident but inaccurate commentary | File identity is unchanged. The commentary supplies no independent confirmation. |
| Bind a note to the result alone, then change the input while keeping the result | A note about the bytes can survive. A conclusion about the input can go stale. |
| Bind a note to the inventory, then change one unrelated file | The old inventory is different even when the explanation still applies. This is a cost of conservative binding. |
| Add a file, remove a file, change a name or edit the program | A complete comparison must detect the change. |
| Replace the entire folder and accompanying receipt | Internal consistency can survive. Comparison with an independent expectation must report a difference when the recorded bytes or names differ. |
| Change only comments outside the tree | The result of the comparison must stay the same. |
| Have the application report the intended sample and its coverage | If this resolves the interpretation, use that information directly. |

## Limits agreed before implementation

An unchecked mirror for every file risks routine work and stale explanations. A link to a file digest can associate a note with a byte sequence even when two files have different roles. A link to the full inventory and path costs more to maintain across unrelated edits. Test both scopes as optional lookups. No claim about intent follows from either.

A syntax-aware comparison was suggested for Python. An unchanged function can still depend on a changed input or imported helper. A byte comparison has a simpler scope. The experiment needs neither a new language nor a proof of program equivalence.

## What the pilot changed

On ordinary regular-file fixtures, a direct listed-file check passed with an extra file. Recomputing the full GNU list and comparing it to a retained copy detected that difference. Full BagIt validation also detected an extra payload. Both let a valid replacement accompanied by its own new records pass an internal consistency check. That makes a separately chosen expectation relevant. It supplies no evidence of a new integrity algorithm.

Two empty files in different roles have one content digest. So do byte-identical results from different calculations. We dropped the proposed universal file-digest comment key and a separate lookup command. Instead, permit one optional external place for a comment on each relative path in a particular inventory. An unrelated change will require an explicit choice to carry a comment forward. No automated carryover is planned.

Reject the checker if it mistakes a changed inventory for the expected one in scope, consults commentary for a verdict, launches a payload, or silently relaxes an unsupported case. If the complete ordinary procedure ties it, give that procedure equal credit. If application reporting answers the question, make that result explicit. A case designed and evaluated by its authors cannot establish a productivity benefit. Any comparison of user decisions needs previously unexposed recipients and a predeclared outcome.
