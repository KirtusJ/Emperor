# What can a successor know after an interruption?

## Conditions of the example

A script reads datasets A and B. Each contains the number 7. The script emits 7 and sends a request to record a result in an external service. The connection closes before a reply arrives. Another contributor may independently submit an identical result. A is later discredited.

A successor has trustworthy observations of the two reads, local output and outgoing request. No trace identifies the expression that produced the number. No receiver record, retry contract or permission for another submission by this caller has been established. We assume no more than this. The example is constructed. No external submission took place.

## Two separate questions remain open

**Which input mattered?** Hold the order of the reads fixed. One program reads both and returns A. A second reads both and returns B. They generate the same observed record. Change A alone from 7 to 8. Only the first result changes. Thus even a perfect record at the chosen boundary cannot tell us which result depends on A in this sense. A trace that includes the expressions or a verified account of the running program would be different evidence.

**Did the effect occur?** In one history the receiver commits the caller's request and its reply is lost. In a second history the request never reaches the receiver. These histories also agree on all given observations. Even seeing a matching 7 at the destination later would not identify the caller. In the second history the other contributor could have placed it there.

The arguments use the same elementary fact. For histories `h` and observations `O(h)`, a correct decision based only on those observations exists for a yes/no property `P` exactly when `P` is constant on each set of histories with identical observations. Necessity follows because the decision sees identical inputs. For sufficiency, assign each possible observation the common truth value of its histories. This is a statement of identifiability. It supplies no algorithm or cost bound for deciding that value.

The choices of program and receiver outcome can be varied independently here. Four histories give four different pairs of answers with the same evidence. Knowing one answer still leaves the other undecided.

## A practical disposition

| Decision | What the evidence supports | What could change it |
|---|---|---|
| Preserve the result | Keep 7 as recorded output. Reconsider reliance on A. | A correction to the record itself. |
| Recalculate using B | A fresh derivation can justify a new result if B and the method are sound. | B may itself depend on A. Recheck that premise separately. |
| Reuse the original justification | Withhold an assertion that the first result was independent of A. | A reliable link to the actual program and a sufficient argument about its behavior. |
| Repeat, retract or attribute the submission | Keep the effect unresolved. Avoid automatic repetition or deletion. | Evidence tied to this operation, a suitable receiver contract and the applicable authority for the proposed act. |

The first disagreement was whether a second submission could count as a new act once B had been checked. A new scientific justification can exist without authorization for another write. Permission for another contributor to submit the same value settles neither the original outcome nor this caller's permission. Deliberately allowing another submission would change the problem.

A second disagreement concerned whether every attempt should be kept. A complete attempt history at this boundary still cannot answer either question. The choice of what to record should follow the decision it is meant to support. A missing entry in an ordinary log also cannot establish that an attempt never happened.

## Earlier work and limits

- [W3C PROV-DM, §2.1.2](https://www.w3.org/TR/prov-dm/) distinguishes derivation from the mere combination of usage and generation. [Cheney, Ahmed and Acar](https://arxiv.org/abs/0708.2173) treat dependency tracking and approximation in a formal data model. Our two programs are a direct example. Their result about minimal provenance is unnecessary here.
- [RFC 9110, §9.2.2](https://www.rfc-editor.org/rfc/rfc9110.html#section-9.2.2) distinguishes idempotent HTTP semantics and cases where the client has additional knowledge. The example supplies no such guarantee. [Temporal's activity documentation](https://docs.temporal.io/activity-definition) describes how a workflow can rely on idempotency for repeated execution. A caller-generated key is one possible mechanism. A reliable receiver record tied to this caller and operation could also help.
- [PostgreSQL's error catalogue](https://www.postgresql.org/docs/current/errcodes-appendix.html) already has a distinct status for unknown transaction resolution. The need to represent uncertainty predates AI tooling.

No new theorem of distributed systems or general limit on programming languages is claimed. Neither the frequency of these failures nor the benefit of introducing software to handle them has been measured.
