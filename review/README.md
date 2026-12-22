# Method and scope

[What each verifier checks and what remains assumed](verification.md)

Kirtus Justus commissioned an Adversarial Claim Review of Emperor. The inquiry begins with a practical question. Where do current tools and working habits fail people, AI collaborators and the systems executing their work?

The investigation starts without an assumed product, language, format, implementation, programming style or compatibility obligation. Python and other scripting environments are central. A helpful outcome could be a documented practice, a refinement to an existing tool or evidence that a proposed improvement has no useful role.

## How an assertion advances

1. Give a concrete task, actor and decision. Separate what the actor needs to decide from what the actor would like to see.
2. Identify what the best available existing workflow can establish. Include a capable user who has read the documentation.
3. Look for an example that defeats the proposed need, a case that defeats the existing workflow, and an observation that would distinguish them.
4. Agree on a comparison before constructing anything. Prefer the least costly way to obtain the missing evidence. Include time to understand, adopt, correct and remove the proposed change.
5. Check any construction against adverse cases, independent evidence and a clean reproduction. Keep the comparison conditions and negative results.
6. Decide what can be claimed for the exact case. Reopen a conclusion when an assumption changes. A working tool, a proof, a successful example and permission to deploy it require different evidence.

This is a local application of ACR. Initial grounding closed on 21 December 2026 UTC. During construction we consult primary sources where they change an experimental decision. Each baseline preserves an observation with its scope. A release decision is separate.

## Evidence and independence

Initial dispositions were elicited separately. The coordinator committed no candidate to the other participants and recorded an initial view before reading theirs. Later exchanges deliberately shared objections and source material. Reviewers can be wrong together. Different sessions on a shared host are neither independent experiments nor a sample of developers. A preference remains a preference even when unanimous.

Technical statements below the level of an experiment may rest on an inspected specification, a mathematical argument or a published observation. These support different inferences. A source describing an API does not show that the API is widely adopted. A counterexample to a universal rule does not measure how often the rule fails. Reports of experience need an identifiable observation before they count as incident evidence.

## Review coverage

| ACR component | Current question |
|---|---|
| Core | What is the precise claim, its strongest alternative, the disagreement and a reason to revisit it? |
| Mathematics | Can indistinguishable observations support incompatible conclusions? What extra premise would disambiguate them? |
| Science | Can a new calculation support a result without establishing the history of the first calculation? |
| Engineering | What did the interpreter, process, service or machine actually promise at the boundary in question? |
| Cryptography | What does an artifact identifier bind, and who vouches for the observation? Keep integrity separate from attribution and authority. |
| Statistics | Is a number about examples, attempts, independent users, tools or tasks? Do selection and missing data change the inference? |
| Quality assurance | Can another reader find the source and distinguish a proposal, an observation, a failed control and a correction? |

The [specification identifiers](specifications.sha256) refer to the Core and six specialist texts consulted for this focused review. The [research index](index.md) links the experiments. The [protocol](../protocol/README.md) and [first language](../languages/x86-64/README.md) define the scope of the alpha. No claim of method conformance, operational assurance or fitness for critical use follows from opening the review.
