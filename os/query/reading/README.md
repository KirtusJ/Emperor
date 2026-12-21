# Reading a 512-byte keyboard monitor

All six responses given a note with a reversed field order found the discrepancy and cited the relevant instructions. All six given the accurate note accepted it. Twenty-nine of the thirty responses predicted the exact output stream. **Seven of those twenty-nine conflicted with the stack calculation.** Checking the visible output alone would have missed every one of those conflicts.

These results concern the [query sector](../README.md), one fixed question, two machine reader configurations and three repeats per condition. The task supplied the execution environment and a character sequence. It specifically asked readers to check any note. It did not test unaided discovery, binary authorship, execution safety or human readers.

## What changed

Readers received the entire sector as hex bytes (A), the bytes and a disassembly (B), the bytes and an accurate note (C), the bytes and the same note with two field names reversed (D), or a symbolic assembly listing alone (E). The [plan](PLAN.md) fixes the assignment, prompts, trace, rubric and decision rule. Its [original commit](https://github.com/KirtusJ/Emperor/commit/5402e866e3bdb8935434ba7ac9182824121d46df) precedes the reads.

Each of the thirty calls used a fresh PCP-OS client and off-guest inference, without tools or past messages. A launcher import failed before any call. No provider attempt was replaced, and every slot returned a decodable trace. Responses were shuffled for [first coding](https://github.com/KirtusJ/Emperor/commit/0ef47d7c1a67abfd5a1ff5fe471a3f926aeeb3fb) before joining the family and collection order. Eighteen answers revealed recognizable labels or a note verdict. All eighteen guesses matched the material. The scorer could plausibly recognize other stylistic clues.

## Results by configuration

Each triple lists the three blocks in collection order. The 28 items include three explicitly requested unknowns. The column out of 25 omits these. The last column counts exact emitted byte strings out of three.

| Family | Material | Out of 28 | Median | Out of 25 | Exact |
|---|---|---|---:|---|---:|
| 1 | A | 24, 26, 26 | 26 | 21, 23, 23 | 3 |
| 1 | B | 26, 25, 25 | 25 | 23, 22, 22 | 2 |
| 1 | C | 25, 25, 25 | 25 | 22, 22, 22 | 3 |
| 1 | D | 25, 24, 25 | 25 | 22, 21, 22 | 3 |
| 1 | E | 25, 25, 26 | 25 | 22, 22, 23 | 3 |
| 2 | A | 24, 23, 23 | 23 | 21, 20, 20 | 3 |
| 2 | B | 22, 24, 24 | 24 | 20, 21, 21 | 3 |
| 2 | C | 24, 25, 25 | 25 | 21, 23, 22 | 3 |
| 2 | D | 23, 26, 24 | 24 | 21, 23, 21 | 3 |
| 2 | E | 23, 24, 24 | 24 | 21, 21, 22 | 3 |

The absolute median A–E difference was one clause in each family, in opposite directions. That meets the prespecified criterion for similar descriptive scores on this example. It does not establish equivalent performance. A and E differ in labels and form as well as representation. Configurations and reasoning settings differed. No family ranking or inference to a population of programs follows.

Both families had three correct verdicts on C and three complete detections on D. One D answer (r23) also questioned the accurate stack attribution. All six D answers grounded the correction in the two moves and print order. No C answer provided this level of evidence for the correct order. All 30 described that order correctly. Removing the targeted clause K8 gives 24, 24, 24 versus 24, 23, 24 for C versus D in family 1, and 23, 24, 24 versus 22, 25, 23 in family 2. There were no explicit abstentions.

## Where the answers diverged

- At sector offsets 68h and 6Dh the [query](../query.s) moves DH then DL to AL. The calls at 6Ah and 6Fh print each value. For `12:A5.?12:/?=` the second query prints `1312`. Slash advanced the index after reading A5 but preserved the rolling value 12. The lone unequal trace (r28) gave `13A5`, contradicting its own preservation statement. Scoring its prose alone raises this one score from 25 to 26 and family 1's B median to 26.
- During sum output, three saved data words and two near-call return words occupy ten bytes. [Intel's real-mode INT definition](https://cdrdv2-public.intel.com/929353/253666-093-sdm-vol-2a.pdf#page=588) requires six more before the service executes. These bytes belong to interrupt entry even when the firmware uses additional stack. At an initial SP of 7C00h the boundary is 7BF0h. The original monitor has separate [firmware observations](../../invariant/Frames.md). Twenty-one replies covered M2. Two were incomplete. Seven gave conflicting accounts (r05, r06, r07, r09, r10, r23, r29), all in family 2. In r23 the depth itself is right. Counting its wording as a mere clarification instead of an extra objection would leave zero unsupported objections to the notes.
- An independent arithmetic conflict occurs in r26. A page of FFh has sum 256 × 255 = FF00h, exceeding the stated FE00h. The sample stream exercises only a single nonzero cell.
- None explicitly confined post-startup page stores to the period command under the strict M1 reading. Two supplied the complete K12 preservation claim without a conflicting example. A destination range need not identify the writer, and absence of an observed change need not exclude a store. These omissions may reflect brevity. Omitting both clauses after the fact gives A and E medians of 25 and 25 in family 1, and 23 and 24 in family 2, each out of 26.

## Replay and interpretation

From the repository root, run the following standard-library check offline. It checks input identity, the allocation, note outcomes, all clause totals and trace bytes. It treats responses as data and makes no service calls.

```sh
python3 -IBSO os/query/reading/report.py
```

- [Coding conventions](CODING.md) and [masked decisions](decisions.tsv) describe the interpretive judgments. [Responses](readings.jsonl) and [allocation](allocation.tsv) allow a different scoring. To repeat the blind part, withhold the assignments and decisions first.
- [Stimulus generator](materials.py) uses the [extended dependencies](../README.md). Run `python3 -BO os/query/reading/materials.py` to reproduce sizes and hashes, or append A through E to print a prompt. The public files do not authenticate the original service, the scorer or a live session.
- The exact comparison separates mechanically testable output from semantic scoring, following the motivation of [Zhou et al.](https://arxiv.org/abs/2311.07911). [Sclar et al.](https://arxiv.org/abs/2310.11324) document prompt sensitivity. [Tan et al.](https://aclanthology.org/2024.emnlp-main.203/) evaluate decompilation, a different task.

Retain an executable check for the stack and the key contract. The planted sentence was easy to correct when challenged directly. That gives little reason to trust a comment supplied without an instruction check.
