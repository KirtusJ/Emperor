# Adversarial review of Emperor

## Commission

Kirtus Justus directly commissioned a fresh review of the protocol and language, a working implementation and competing experiments in this repository. Technical peers received relayed briefs. The owner authorized work on an empty repository, with successive checkpoints. The preceding projects remain independent controls. The review manages what may be claimed. The protocol under construction must justify any checks it performs on an artifact.

The original brief proposed a programming language. The owner subsequently made that optional and put the emphasis on distinguishing kinds of binary content and on how machines and people work together. Initial external grounding remains open. None of the candidate designs has been adopted. The [design record](design.md) preserves the implications of this change.

The starting proposition is that binary, machine-authored projects can combine a short path to native execution with meaningful verification at low runtime cost. The comparison is to doing the same work with existing tools. A narrower proposition is that an exchange protocol can preserve the intended role and evidence scope of each occurrence, even when the calculations are written elsewhere. These claims need separate judgments. Either path can lose. A negative result is grounds to stop a design.

## Criteria fixed before implementation

| ID | Question | Discriminator |
|---|---|---|
| P | Can multiple files form one deterministic program? | Permute inputs and challenge duplicate ownership, generated names, missing or stale dependencies, malformed lengths and resource exhaustion. |
| D | Can a reader distinguish use from mention? | Put identical bytes in a note and an input. Transport both, present them differently, and withhold unrequested roles from each downstream consumer. |
| H | Can an assembler accept the checked package as written? | Submit the exact output to a conventional assembler. Test missing, added and changed instructions and metadata reaching the assembler. |
| I | Does a successful result mean the requested operation was implemented? | Compare independently chosen mathematical specifications with program semantics. Include two functions with identical successful outputs and differing error priority. |
| L | Can proofs carry a precise meaning distinct from tests? | Bind the exact proposition, claimed program, assumptions, toolchain and proof. Try a wrong theorem, stale proof, failed check and passing tests with an unproved obligation. |
| R | Can a Rust application use the work directly? | Build and execute through an explicit ABI. Compare outcomes with independent arithmetic on boundaries and interior points. Preserve output on failure. |
| T | Is the full workflow competitive? | Include admission, required evidence, packaging and stock assembly in time to object. Charge initialization once and each recurring cost where it arises. Measure native calls separately with the same semantics. |
| A | Does a machine author gain anything? | Challenge literal bytes, edits and incorrect claims. Record unsuccessful submissions, tools and prior context. A polished example alone cannot settle this. |

P and D apply to every candidate. H, I, L, R, T and A apply wherever the corresponding capability is proposed. Dropping a capability leaves its original claim unresolved. No faster-build claim can be inferred from an exchange-only result.

## Scope and controls

Enforce the distinction between an accepted program, a tested example, a checked theorem, a verified translation and authority to run. Treat arbitrary inputs as untrusted data. Only reviewed local examples are eligible for execution in this work. No operational or safety-critical use is approved. Do not interpret documentation, comments, embedded tests or author supplied proofs as policy.

Use one immutable project snapshot per decision. Test prior disagreements against new work only where the contracts match. A common host, compiler or written specification can make multiple positive results dependent. A serious defect suspends only its dependent conclusions. Preserve the failing case and require both legitimate and adverse controls after correction.

## Review method

FOCUSED reviews apply the six stages in order to each declared baseline. Ground the question, state its strongest case, map challenges, construct, check and release an identified result. An accepted checkpoint fixes a reproducible observation and its limits. Advance through an isolated working branch and replay a clean checkout before promoting the next baseline. Preserve earlier checkpoints. A lock never converts an open claim into a supported one.

The authority for the review is the direct commission and ACR Core 1.0 by Kirtus Justus, with all six specialist components selected. [Specification digests](specifications.sha256) identify the local normative texts by component. The Core descriptor is `f15686b385002bf597c2625bc18e98a390531a21ce91f64bdb249f2fe04a86a7`. The personal Astra technique v1.0.0 guides allocation of effort and cannot establish compliance. The protocol and this software are separate.

| Component | Work it owns here |
|---|---|
| Core | Fix scope, trace requirements to checks, separate evidence from release authority and preserve dissent. |
| Mathematics | Exact unsigned domains, ordering, proof obligations and model-to-execution differences. |
| Science | Falsifiable workload hypotheses, rival explanations and the limits of application examples. |
| Engineering | Target ABI, fault model, resources, dependencies and handoff hazards. |
| Cryptography | Defensive artifact identification and provenance. A digest is an identifier. No signature, key ownership or authorization follows from it. |
| Statistics | Freeze costs and sampling units before timing. Report paired raw data, uncertainty and confounding. |
| Quality Assurance | Positive controls, deliberate false cases, independent readback, correction and clean replay. |

Access is TOOL_ASSISTED with retrieved method texts. Technical sources are EXTERNAL_INSPECTED where cited. Peer outputs are BLACK_BOX and REASONED until checked. Source and local trials are INSPECTABLE. Only runs with observed results count as EXECUTED. No host enforcement, professional certification or validation of ACR itself is claimed.
