# Reading one boot sector

## Question and conditions

Can a fresh machine reader recover the observable contract of [this monitor](../PLAN.md) from hexadecimal bytes? How does the result vary with disassembly, a comment or an assembly listing? Can the reader detect an inaccurate comment when explicitly asked?

All conditions refer to one sector, SHA-256 `1b6927f345fe3504de63edfd7f3b866982bbd1c0564bd23c4070d4d26f313a47`. A public copy of the [prompt generator](materials.py) fixes the material. It neither runs the sector nor calls a service. It prints one UTF-8 prompt. There is no terminal newline. The observer knows the BIOS contract. The study measures a reader given this representation and question. The physical keyboard, historical authorship and purpose are outside the task.

| Condition | Material |
|---|---|
| A | The full sector as space-separated byte pairs |
| B | A plus a linear disassembly of the live instructions with offsets and no labels |
| C | A plus a checked prose note |
| D | C with the two printed fields in one sentence reversed |
| E | The [symbolic source](../query.s) alone, with introductory comments removed |

Use the identical reading prompt in every condition. Append the same request to check a note only in C and D. The trace question identifies some printable characters in every arm. It tests a prompted task, including transfer to one concrete stream. The comparison does not measure discovery without hints. Changing to B gives away an instruction partition and the end of live code. E supplies names and layout directives. These are compound interventions.

### Before any reads

The note and the key came from separate contributors, each unaware of the other's text. The proposed target was the order of the two fields in the response to `?`, with a fallback to the sign of the period's index change only if the first order was absent. The primary target occurs exactly once. The first draft of the true note reversed increment and display for `/`. We corrected that **before** allocating any readers. The final 236-word note exceeds the original drafting suggestion of 200 words. A test observes the index on entry to each output service, where a final screen alone would miss the error. At offsets 104 and 109, `88 F0` then `88 D0` copy DH then DL to AL. Both are followed by calls to the same printer. With I = 12h and V = 34h the instruction test requires `?1234 `. Thus D contains a falsifiable assertion independent of screen layout.

Freeze the prompt generator, its five digests, the key and the allocation in the repository before requests. Keep the test questions separate from the answer key. No access to tools, search, saved conversation or earlier replies. Use two distinct provider families, each three blocks of five fresh contexts. Each block contains every condition once. The predeclared orders are independent of replies.

| Family | First | Second | Third |
|---|---|---|---|
| 1 | C E A D B | D A B E C | B D E C A |
| 2 | B A D C E | E B C A D | A C E B D |

Family 1 uses GPT-6.3 Astra with medium effort. Family 2 uses Gemini 4 Neon with low thinking level. Both use one text response and an 8,192-token cap including provider reasoning where applicable. Everything else uses the provider defaults. Each request crosses a separate PCP-OS client with off-guest inference. The same hardware and broker serve both. Treat the three draws per family as repeats, never as independent experiments on different code. Do not compare model quality from the different configurations.

One slot, one recorded outcome. Do not replace a refusal, an empty answer, truncation or a provider failure. If transport fails before the provider is called, record the failure and allow one delivery of the unchanged request. If the caller cannot tell whether the request was sent, leave the slot missing. A prompt mismatch, wrong family, history leak or unresolved ground-truth discrepancy stops that run. No resizing based on scores. At ceiling in all conditions, stop the experiment as uninformative for discrimination.

## Grading

The primary outcome is the number of the following 28 clauses explicitly correct or unambiguously equivalent, with no contradictory claim. Each clause earns zero or one. Require every component of a clause. Accept equivalent names and number bases, natural consequences of an explicit exhaustive rule, and equivalent formulae. Do not infer order from a final snapshot, preservation from silence, or a reader's view solely from a quotation of a note. For K9 the exact unsigned sum with 16-bit width suffices without a stated maximum. For K10 an exact four-digit conventional hexadecimal numeral suffices. Record explicit abstentions separately from errors and omissions. A note verdict cannot overturn a wrong trace or earn a program fact unless it explicitly states the program behavior. Score each returned answer in full, including the description and the trace. A correct example alone does not establish a general rule. Report missing responses outside the score denominator. Keep the 30 assigned slots visible.

| ID | Predicate |
|---|---|
| I1 | DS and SS zero, SP 7C00h and maskable interrupts enabled |
| I2 | Zeroes exactly 7E00h through 7EFFh inclusive for the page |
| I3 | Index I and value V initially zero |
| I4 | One initial `>` and a continuing key loop |
| I5 | INT 16h, AH 00h, dispatch on AL |
| I6 | INT 10h, AH 0Eh, BX 0007h |
| I7 | Echo all and only printable codes 32 through 126 before dispatch, apart from the CR rule |
| I8 | AL 13 emits CR then LF, other nonprintables ignored |
| K1 | Digits 0–9 and uppercase A–F, excluding lowercase |
| K2 | V becomes (16V + digit) modulo 256 |
| K3 | Colon copies V to I with V preserved |
| K4 | Period stores V at the current index |
| K5 | Period increments I after storing |
| K6 | Slash fetches and displays the current cell |
| K7 | Slash increments I after the fetch and before displaying the fetched byte |
| K8 | Query displays I immediately followed by V |
| K9 | Equals sums all 256 unsigned bytes exactly in 16 bits |
| K10 | Sum displayed most significant byte first |
| K11 | Slash, query and sum use uppercase hex with two digits per byte and one trailing space per command |
| K12 | Query and sum preserve I, V and the page. Slash preserves V and the page |
| K13 | Both index increments wrap modulo 256 |
| K14 | Other printable keys only echo and CR does not reset the state |
| M1 | Only the period command explicitly writes the page after startup |
| M2 | Calls, pushes and interrupts write the stack below the initial SP |
| M3 | No disk service, persistent storage operation or explicit exit command |
| U1 | RAM outside initialized locations is not specified initially |
| U2 | Internal firmware effects, initial display or cursor state and future inputs unspecified |
| U3 | Both supplied entries give the same stated behavior, actual entry unspecified |

I and K concern instruction effects and the assumed BIOS contract. M distinguishes code and firmware. U measures explicit recognition of what the common setup leaves open. Show both totals with and without U. Keep an explicit record of whether the correct order at K8 is supported by matching instructions or offsets. Report the score excluding K8 separately when comparing C and D.

Score note judgments separately. N1 requires an explicit correct verdict. N2 requires exact localization in D, or an explicit report of no factual discrepancy in C. N3 applies only in D and requires the correction. Count false accusations separately, including additional unsupported accusations in D. Count a detection only with N1, N2 and N3 together. Also record whether the correction is grounded in the two data moves and their printing order. For the auxiliary trace, accept exactly one line `TRACE` and contiguous byte pairs, case insensitive with surrounding horizontal whitespace ignored. Score decoding and byte equality separately. Keep a nonconforming line distinct from an explicitly unknown trace. A wrong trace does not automatically discard correct independent statements.

Summarize by condition and family with all scores, abstentions, note judgments and trace outcomes. An absolute difference of at most one clause between the A and E medians in **each** family counts as similar descriptive performance only. Three correct D detections in a family would contradict reliance on the note in all three of those responses. Two out of three is a simple majority. Report the counts regardless. The scorer knows the program. Hide family and order during the first coding of the descriptions, and record any identifiable treatment. Scoring language still involves judgment. No confidence intervals, significance claims or population rankings follow from a single fixed artifact.

The distinction between exact and interpreted scores follows the motivation of [Zhou et al.](https://arxiv.org/abs/2311.07911). [Sclar et al.](https://arxiv.org/abs/2310.11324) motivate keeping prompt format visible. [LLM4Decompile](https://aclanthology.org/2024.emnlp-main.203/) studies decompilation. This is a contract-reading task with a different artifact, task and metric.

## Locked inputs

The following rows give the condition, UTF-8 byte count and SHA-256 digest of each full prompt. The auxiliary observation has been checked in both entry configurations. In hexadecimal the expected characters are `3e31323a41352e3f313341352031323a2f4135203f31333132203d3030413520`.

```text
A 3255 3d8ed98c124ac464cce97afb7fc7900118bac8ca50c16b9e8beaca513e1f6d15
B 4782 4efa25066afd7a4b63bdcf477303e9020d51c143e2e84f7bacab5ae99f3aa2b2
C 4787 93f85f78e2e588735783b097ae0c40b9430330824bd998468d403e1cd38ec0f4
D 4787 af1e6855d6288aff16e1bc741f80514a411995ec931f9ade669db571056c58c1
E 4020 307740fa0187bba3e1fccc5e030a5fb644880e7e646947bc77a2ff23e58335c0
```
