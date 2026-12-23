# Audit before building further

[Cells](../../languages/x86-64/cells/README.md) · [Typed loops](../../languages/x86-64/fold/README.md) · [Research index](../index.md)

December 23, 2026. Commissioned by Kirtus Justus, carried out by Claude. Subject: Emperor [2734ae2](https://github.com/KirtusJ/Emperor/tree/2734ae2d2ebcf015e54b6c93853e59adbe38bc72) (`main`), and EH02 at [22cb4ed](https://github.com/KirtusJ/Emperor/tree/22cb4ed/languages/x86-64/cells), the profile in this branch that [Humboldt](https://github.com/KirtusJ/Humboldt) and [Humboldt OS](https://github.com/KirtusJ/Humboldt-OS) rest on. Second receiver: [Splendida 3308da3](https://github.com/KirtusJ/Splendida/tree/3308da36d0a61936a42b1e9d6bcde926e40e100f).

## Result

- **`main`: no program was found that a receiver accepts and that then does something else than the receiver says.** 13 of its refusals and limits have no test. Four of them matter for safety or for the count.
- **EH02: no program was found that leaves its memory, its code or its two exits. One promise was wrong**: how far code can run between two steps. Its tests missed several rules. The promise is corrected and the tests are extended in this branch. No rule had to change.
- Nothing that Humboldt runs uses a profile of `main`. It rests on EH02 alone. EH02 has no second receiver by another author, as the typed loops have in Splendida. That is the largest open point.

## Findings

| | Where | What | Weight | State |
|---|---|---|---|---|
| E1 | EH02, README and `check.rs` | "At most 32,000 bytes of instructions between two steps" is false | Medium | Corrected here. Humboldt's own page and Steelman still say it |
| E2 | EH02, what the host has to do | Three duties were missing | Low | Added |
| E3 | EH02, README | Four statements were too strong or not exact | Low | Corrected |
| E4 | EH02, `test.py` | Six rules could be taken out without any test failing | Medium | Tests added |
| M1 | `fold/src/body.rs:50` | Nothing tests that SETcc may not write to memory | Medium | Test proposed |
| M2 | `fold/src/body.rs:133`, `:134` | Nothing tests that OR and XOR with a byte make a byte | Medium | Test proposed |
| M3 | `fold/src/packed.rs:166` | Nothing tests that a fenced image has one length | Low | Test proposed |
| M4 | `fold/src/register.rs:6`, `:79` | The two limits of ER01 are not tested | Low | Test proposed |
| M5 | `fold/src/register.rs`, `envelope.rs` | Seven of the offsets that errors name are not tested | Note | Test proposed |
| M6 | `cargo test` in `fold` | It passes with wrong bytes in the encoders of EW01, GB01, P32F and P64F | Note | Open |

M1 to M5 are mistakes in tests, not in receivers. The rules are there and work. The proposed test is one file, [`refusals.rs`](../../languages/x86-64/fold/tests/refusals.rs). It needs no other change, so `main` can take it as it is.

### E1: many returns

A function has to count when it is entered, and a way through it without a count has at most 32,000 bytes. But when a call returns, the caller goes on where it was, without a count. If 131,000 calls are open, which 1 MiB of stack allows, 131,000 ways can follow each other.

Humboldt's Linux command accepted and ran such a program: 131,000 steps, and then 4.2 GB of instructions without one. That took 0.5 seconds with additions and 9.4 seconds with divisions.

What holds instead: after n steps at most (n + 1) × 32,016 bytes have run in all. Every byte belongs to one way, each count begins one, and the count itself has up to 16 bytes. So a program still ends, and a limit in steps is still a limit in time. Only a host that wants to interrupt *between* two steps cannot rely on them. Humboldt OS does not: it uses the timer of the processor.

### E2 and E3: duties and statements

The host also has to catch an instruction the processor does not have (`popcnt` before about 2008), has to expect that POWER is called on a full stack, and must give r14, r15, rsp and the upper halves of rcx and rbx back as the rules want them. The gates of Humboldt on Linux and Windows do all three. A power was called 90 times around the last bytes of the stack, on Linux and with the Windows command in Wine. Each call worked or ended as a fault of the program.

The highest byte an address can reach is 6 GiB + 13 and not 6 GiB, since an access has up to 16 bytes. SETcc writes the lowest byte of rcx or rbx and not 32 bits, which keeps the rule. A wrongly guessed conditional jump cannot form an address outside the range, but the page said that about every guess of the processor. Nothing was shown about guessed returns. And the offset the receiver names is one where a rule is broken, not always the first.

### E4: rules without a test

307 small faults were put into `check.rs`, one at a time. The old test did not notice when

- `lea` may use r14 or r15, or either may be stored: a program then sees how many steps are left, or where it is,
- a way of exactly 32,000 bytes starts again at 0, or a short way hides a longer one to the same place: code then runs further without a count,
- a jump of more than 64 KiB is read wrongly,
- a call at the end of the longest way is refused, which is harmless.

The new test notices every one of the 307 that changes what is accepted. It has a part where the processor is the judge: [`processor.rs`](../../languages/x86-64/cells/processor.rs) runs each of the 48,283 accepted instructions alone and looks at length, registers and addresses. All 48,283 are right, on this machine and on GitHub's.

### M1 to M5: what a mistake would let through

654 faults were put into the receivers of `fold`. 508 made `cargo test` fail, 9 did not compile, and 109 of the other 137 were noticed later in the workflow [`fold.yml`](https://github.com/KirtusJ/Emperor/blob/2734ae2d2ebcf015e54b6c93853e59adbe38bc72/.github/workflows/fold.yml). Of the last 28, 15 change nothing. The other 13 are these:

- **M1.** `41 80 f8 0a 41 0f 94 02` compares a byte and then writes the result to the address in r10. Without line 50 it would be accepted as a write to a register.
- **M2.** `or r8b, 2` after a comparison would still count as a bit. An event could then add 2 or 3 to the count, where the model adds nothing.
- **M3.** The start of a P32F or P64F image would be accepted as the whole, even an empty one. The bindings always pass whole symbols, so only the command `emperor-packed` would be wrong.
- **M4.** Nine cuts in a bank, or a body of 193 bytes. Both would still be computed correctly. They are outside the profile.
- **M5.** Refusals would name another place.

M6 is a matter of order. The bytes of these encoders are compared with stored files only in later steps, which need Splendida. Whoever runs only `cargo test` sees nothing. Comparing `encode` with the files in a unit test would cost a few lines.

## What was tried

| Part | How | Result |
|---|---|---|
| Emperor's own checks | All of `alpha`, `sector` and `fold` from a clean copy. The Lean jobs only on GitHub | All pass |
| EF01, ER01, EW01 | 24,000 random programs and 4,671,600 changes of one byte. The 646,824 of them that were accepted ran on the processor, 788,622,000 calls in all, against the model. Input, output and tables lie at protected pages, and the unused bits of all arguments are random | No difference |
| P32, P64, GB01 and the fenced forms | 400 random policies, 7 block widths, both conventions, 1,265,376 calls | No difference |
| SP01 | 833 accepted spellings around 217 limits, and 2,457,000 changed ones judged | No difference |
| Emperor against Splendida | 3,000 random programs, 24,452 that both refuse, 1,640,400 changed ones, and the full table of 65,536 steps for each accepted one | No difference |
| Boot monitor | 40,000 random keys, while the firmware leaves anything in every register it may change | No difference |
| EH02, instructions | Every accepted form on the processor, then again with other values in rsp, r14 and r15 | No difference |
| EH02, jumps and ways | 6,000 random programs, judged a second time by looking back from the end. Another 3,000, and the 39 written by hand, also by Humboldt's own receiver | The same verdicts |
| Documents | All 872 links. The commands in 55 documents, as far as they do not need Lean, a download or a file of your own | No broken link, no command that does not fit its version |

The comparisons of the typed loops and of EH02 were also given planted mistakes. They noticed 40 of 40 and 20 of 20.

## What was not tried

- One Intel processor here and the ones GitHub uses. No AMD.
- Nothing about time, caches or guessed reads. [Issue 4](https://github.com/KirtusJ/Emperor/issues/4) stands as it is: the fences are in place, and nobody has measured what they achieve.
- The boot monitor on real firmware, and its tests that need a pinned firmware or a plugin. No workflow runs those.
- The Lean proofs were not read. Policies were not compared with what their applications ask for, see [issue 5](https://github.com/KirtusJ/Emperor/issues/5).
- The translator of Humboldt. EH02 does not need it to be right, but programs do.
- Rules, receivers, tests and this audit of EH02 have the same author. What the processor and Unicorn say is independent of that. The rest is not.

## What should come next

1. A second receiver for EH02 by somebody else, written from the rules without looking at `check.rs`, as Splendida does it for the loops. With `test.py` and the 48,283 forms it can be compared in minutes.
2. `refusals.rs` in `main`.
3. The corrected sentence in Humboldt's `docs/EH02.md` and `acr/03_Steelman.md`.

## Repeat it

On Linux x86-64 with `rustc`, Python 3 and Unicorn, from this folder:

```sh
./run.sh ../../../Splendida          # half a minute. With a number behind it, that many times as much
python3 -I faults.py COPY 40         # COPY: another checkout of Emperor, which is changed and changed back
```

`run.sh` runs only programs it makes itself. [`host.rs`](host.rs) is the part that enters them, [`loops.rs`](loops.rs), [`tables.rs`](tables.rs), [`receivers.rs`](receivers.rs) and [`monitor.py`](monitor.py) are the comparisons. EH02 has [its own test](../../languages/x86-64/cells/README.md#checks).
