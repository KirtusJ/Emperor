# Emperor x86-64 · Programs in cells

EH02 is a profile for programs of any shape and any size. A receiver decides from the exact bytes alone whether the program

1. reads and writes only the memory it is given,
2. runs only its own instructions, from their beginnings,
3. ends after a number of steps its caller sets, and has run at most (n + 1) × 32,016 bytes of instructions after n of them,
4. reaches the outside only through two exits its caller controls.

It says **nothing about what the program computes**. The [threshold](../README.md) and [traversal](../fold/README.md) profiles prove more about less: they fix the shape of one kind of function and compare it with a policy. EH02 is for the other case, where there are too many programs to have a policy for each, and where the question is only what a program can touch.

[Humboldt](https://github.com/KirtusJ/Humboldt) uses it for everything it runs, and [Humboldt OS](https://github.com/KirtusJ/Humboldt-OS) for its kernel, its drivers and all of its programs. The receiver there is a Humboldt program of 1,429 bytes and gives the same verdicts as [`check.rs`](check.rs).

## Check a program

```sh
rustc --edition 2021 -O check.rs -o check
./check < sum.bin
```

Status 0 means accepted. Status 1 means not accepted, and an offset where a rule is broken is named: that of the first instruction the profile does not have, or else of the first jump or way that is not allowed. Status 2 means trouble with the input. No function here loads or runs a program.

[`sum.bin`](sum.bin) has 51 bytes and adds the numbers of a list:

| Offset | Bytes | |
|---:|---|---|
| 0 | `40 31 c0` | xor eax, eax |
| 3 | `40 b9 00 00 00 10` | mov ecx, 0x10000000, where the list lies in the cell |
| 9 | `49 83 ee 01 0f 82 ad ff ff ff` | sub r14, 1 and jb STOP: one step |
| 19 | `48 83 fa 00` | cmp rdx, 0 |
| 23 | `0f 84 15 00 00 00` | je 50 |
| 29 | `49 8b 74 0f 00` | mov rsi, [r15 + rcx + 0] |
| 34 | `48 01 f0` | add rax, rsi |
| 37 | `40 83 c1 08` | add ecx, 8 |
| 41 | `48 83 ea 01` | sub rdx, 1 |
| 45 | `e9 d7 ff ff ff` | jmp 9 |
| 50 | `c3` | ret |

Nothing in it checks that the list is as long as rdx says. It does not have to. An address in this profile cannot leave the cell, and the host protects what the program may not use.

## The rules

Every rule concerns one instruction, or one jump and the place it lands. There is no analysis of values.

**Registers.** r15 is the start of the memory and only allowed inside addresses. rsp is only used by calls and returns. r14 holds the steps left and changes only by counting. Every write to rcx and rbx has 32 bits, which clears the upper half, or changes only the lowest byte. The other eleven are free.

**Addresses.** Always `[r15 + i + d]`, where i is rcx, rbx or nothing, and d one signed byte or a number from 0 to 2^31 - 1. So an address lies between 128 bytes before the memory and 6 GiB behind its start, whatever was computed before. The largest one is 6 GiB - 2, and an access there can have 16 bytes, so the last byte is 6 GiB + 13.

This does not rest on any comparison. So a conditional jump that the processor guesses wrongly does not lead out of this range either. This says nothing about other guesses, such as where a return leads, and nothing about what can be learned from the time something takes.

**Counting.** `49 83 ee kk 0f 82 dd dd dd dd` takes k from 1 to 127 steps and leaves to STOP when none are left. `40 b8` and a number of four bytes may stand before it. A jump backward and a call must land on such a place. A way starts at the beginning or behind such a place. It runs forward only, over every jump, and a call belongs to it, but not what is called: that begins with a count and has ways of its own. The receiver adds up the longest way to every instruction. More than 32,000 bytes are refused.

So each count allows one more way of at most 32,000 bytes, and the count itself has up to 16. That gives the limit for n steps above. It is **not** a limit for the time between two counts. When many calls return one after the other, each still runs the rest of its way. With 1 MiB of stack that can be 131,000 calls and 4 GB of instructions, half a second to ten seconds on one machine. A host that has to interrupt sooner needs a clock, or a smaller stack.

**Jumps.** `jmp`, conditional jumps and calls have a distance of 32 bits. A jump forward lands on the start of an instruction. The program ends with a jump or a return. Two exits lie before the first instruction:

| Offset | |
|---:|---|
| -64 | STOP ends the program |
| -48 | POWER is called with a number in edx and asks the host for something. The host counts what it costs |

**Instructions.** All but jumps, calls and returns have a REX byte, after `66` or `f3` where there is one. No other form is allowed.

| | |
|---|---|
| two registers | `01 09 21 29 31 39 85 89`, `0f 40-4f af b6 b7`, `f3 0f b8 bc` |
| register and number | `81 83` /0 /1 /4 /5 /6 /7, `c7` /0, `b8-bf`, `c1` /1 /4 /5 /7 |
| one register | `d3` /1 /4 /5 /7, `f7` /2 /3 /4 /6 /7, `0f 90-9f`, `0f c8-cf`, `99` |
| memory | `8b 89 88`, `66 89`, `0f b6 b7`, `c6` /0, `80` /7, `f3 0f 6f 7f` |
| address only | `8d` with an index byte. It touches no memory |
| vectors | `66 0f 74 ef 6e 70 d7` |

`f7` /4 is `mul` with a register, rax times that register without a sign. Humboldt has used it since version 0.4 for the upper half of a product, and this profile has it since 31 December 2026. It changes rax, rdx and the flags, which are free, cannot fault, and needs no rule of its own.

## What the host has to do

Reserve the whole range of an address without access, 128 bytes before and 6 GiB + 14 behind the start, and open the parts the program uses. Set r14, and clear the upper halves of rcx and rbx. Give calls a stack of their own with protection at its end. Catch the faults of memory and division, and the one of an instruction the processor does not have: `f3 0f b8` (popcnt) is missing before about 2008. `f3 0f bc` (tzcnt) runs everywhere, but without BMI1 it leaves another result for 0. Keep the code and all writable memory apart. Then ask the receiver, and enter the exact bytes it accepted.

POWER is entered on the stack of the program, which can be full. When it returns, r15, rsp and the upper halves of rcx and rbx have to be as the rules want them, and r14 must not have grown.

The verdict is worth no more than this list. A host that maps something else into the range hands it to the program.

## Checks

`python3 -BI test.py` needs `rustc` and [Unicorn](https://pypi.org/project/unicorn/), and Linux on x86-64 for the fourth part. It takes three minutes.

| | |
|---|---|
| Rules | Seven programs have to be accepted, and 33 that break one rule each have to be refused. So do all jumps but sixteen, and counts of anything but 1 to 127 |
| Jumps and ways | 6,000 programs of random jumps, calls and counts are judged a second time by another method, which looks back from the end. 2,299 are accepted by both, 3,701 by neither |
| Changes | Every byte of `sum.bin` becomes every other value: 13,005 programs, of which 2,428 are still accepted. Each runs six times from random registers in Unicorn. All 14,568 runs ended, and none touched anything outside its cell and its stack |
| The processor | [`processor.rs`](processor.rs) first makes sure that the accepted forms of an instruction are the known 48,309. Then each runs alone from random registers. The processor confirms the length, that rsp, r14 and r15 stay, that rcx and rbx keep 32 bits, and that every address lies in the range. Then it runs again with other values in rsp, r14 and r15, and the program can see no difference |
| The tests | 20 faults are put into the receiver, one at a time. Each is noticed |

In Humboldt's own tests this receiver and the one written in Humboldt agree on 89,653,248 combinations of prefix, operation and operands and on 5,000,000 altered programs. Capstone confirms the 143,355 forms they accept.

Both receivers, the rules and the tests have one author. A misunderstanding they share about the processor would show up in the fourth part, on the processors it has run on (one Intel, and those of GitHub). Another one would not. The rules are stricter than those of their predecessor EH01, since a [review](https://github.com/KirtusJ/Humboldt/blob/main/acr/04_Reviews.md) showed code there that ran five million additions without a step.
