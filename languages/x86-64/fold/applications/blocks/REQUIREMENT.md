# Counting completed block delimiters

This is the first task supplied after the [receivers were frozen](../../STUDY.md). The selector had no implementation role. The request was issued at 13:44:43 UTC on 21 December 2026. One delivery returned no task or partial answer. The same selection criteria were sent again with a request for brevity. A single specification arrived at 13:46:59 UTC. These requirements are recorded before writing application code.

## What is counted

Scan a raw byte stream from left to right. Count completed, non-nesting `/* ... */` spans. Identify slash with 2Fh and star with 2Ah. Save the final pending state. The initial state is 0. The table specifies all 256 inputs from each possible starting state. The number before a comma is the next state. The number after it is the increment.

| Starting state | Slash | Star | Any other byte |
| --- | --- | --- | --- |
| 0 · outside | 1, 0 | 0, 0 | 0, 0 |
| 1 · outside after slash | 1, 0 | 2, 0 | 0, 0 |
| 2 · inside | 2, 0 | 3, 0 | 2, 0 |
| 3 · inside after star | 0, 1 | 3, 0 | 2, 0 |

Empty input emits nothing and preserves the initial state. There is no imaginary byte at the end. A partial span adds nothing until a later chunk finishes it.

| Input from state 0 | Final state | Count |
| --- | ---: | ---: |
| `/*/` | 2 | 0 |
| `/**/` | 0 | 1 |
| `//*/*/` | 0 | 1 |

All four states are reachable by the respective prefixes empty, `/`, `/*` and `/**`. The suffix `*/` separates either inside state from either outside state by the count. A slash separates states 2 and 3. The suffix `**/` separates 0 and 1. Thus the history requirement is genuine even if the observer sees only the count.

## Scope of the comparison with C

The selector cited [C11 draft N1570 §6.4.9](https://www.open-std.org/jtc1/sc22/wg14/www/docs/n1570.pdf#page=93) for the two delimiters and non-nesting rule. The table is authoritative for this exercise. It gives quotes, escapes and line endings ordinary byte behavior. In particular `//` has no special line-comment meaning. The third example would be read differently in C. The intended use is scanning streams with these two delimiters alone. This result must not be used to count or remove comments in C source files.
