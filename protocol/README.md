# Emperor binary development protocol · Alpha 1

This protocol separates the program, the intended change, observations about it and permission to use it. A machine can submit a binary program directly. A reviewer can reason about the entire program without trusting a description supplied alongside it. Source bytes remain ordinary files. Each language profile defines how to interpret them.

## Receiver procedure

1. **Fix the question independently.** Identify the input snapshot, intended operation, target, calling convention and allowed effects. When editing a record, specify what must remain unchanged. When admitting code, choose an approved byte set or a precise supported theorem. If two interpretations would change the decision, hold until the ambiguity is resolved.
2. **Obtain stable inputs.** Read bounded data from an agreed transport. Keep the exact snapshot. A later read of the same path can return different bytes. Establish the authority for references separately. Neither a file name nor a matching list delivered alongside the proposal authenticates it.
3. **Apply the chosen check.** Compare entire bytes, including length. For multiple approved alternatives, check for read errors even after an earlier match. For a language claim, select the profile and supply the expected parameters yourself. A malformed frame, unknown profile, unsupported instruction, stale answer or failed check withholds approval. Do not run submitted programs, scripts or dependencies during receipt.
4. **Look for an adverse case.** Include a wrong answer a plausible consumer would accept. Ask which observation would distinguish it. In a bounded field change, compare everything outside the field. In research work, check the population or units separately. Record a counterexample when the evidence permits it.
5. **Return a scoped finding.** Preserve the requirement, profile, exact object or trusted identifier, method, result, unresolved assumptions and important failures. If a program or claim changes, check the new pair. If an interrupted action may have had an effect, first obtain independent evidence of the outcome.
6. **Make a separate use decision.** Use a protected local reference or the owned snapshot that was checked. Applying a patch, packaging an object, linking it, calling it and releasing it each add assumptions. The examples provide no execution permission. They do not enforce isolation, scheduling, safe installation or hardware behavior.

## What the results mean

| Evidence | What it can establish | What still needs a decision |
|---|---|---|
| Complete inventory comparison | Which regular-file names and contents matched in the stated scope | Origin, authority, ignored metadata, current snapshot |
| Full byte equality | Identity with a particular known string | Correctness of the reference and requested interpretation |
| Unit or emulator test | A named observation on the selected cases | Other inputs and real platform behavior |
| Counterexample | Failure of a universal claim under its premises | Frequency and consequences in service |
| Checked theorem | A stated implication in an explicit mathematical model | Correct modeling, tools and correspondence with the machine |
| Received acknowledgement | What the trusted receiver actually acknowledged | Unobserved remote effects or later changes |

These are independent questions. A failed firmware comparison remains on record even when separate tests pass. A new calculation can establish that an earlier result was impossible without identifying who caused it.

## File organization

For a single file, retain the raw bytes directly. For a project, choose a fixed layout and an externally retained inventory. The [worked example](../examples/transfers/README.md) regenerates the entire sorted list with GNU tools. A check of only the listed names misses added files. The example assumes stable regular files in a controlled directory. Do not point it at an arbitrary untrusted tree.

An author can supply a separate note, for example `comments/sizes.bin.md` for `files/sizes.bin`. A README or a reader report can serve the same purpose. Notes are optional, may be wrong and are never instructions to the receiver. No search, metadata, automatic carryover or hidden build step is required.

For one of a few trusted references, use [cmp](https://man7.org/linux/man-pages/man1/cmp.1.html). GNU cmp returns 0 for equality, 1 for difference and 2 on trouble. A chain of fallback shell commands can mask the first error. The [native example](../native/replay.py) checks each status and rejects ambiguity. No universal inventory or disassembly tool is part of the protocol.

## Profile selection

The first [x86-64 language profile](../languages/x86-64/README.md) uses a raw instruction stream. SP01 names a single request for one mathematical property of that stream. The eight-byte request header belongs to communication with a proof assistant. It is never part of the native source. A target with a different register convention or a different meaning requires separate identification. A valid answer for an unchanged function cannot be reused for a different goal.

The [review method](../review/README.md) uses Adversarial Claim Review to plan and challenge the procedure. ACR and its specialist modules retain their own specifications. Emperor does not implement or replace those specifications.
