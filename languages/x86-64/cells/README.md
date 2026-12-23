# Emperor x86-64 · Programs in cells

EH02 is a profile for programs of any shape and any size. A receiver decides from the exact bytes alone whether the program

1. reads and writes only the memory it is given,
2. runs only its own instructions, from their beginnings,
3. ends after a number of steps its caller sets, and runs at most 32,000 bytes of instructions between two of them,
4. reaches the outside only through two exits its caller controls.

It says **nothing about what the program computes**. The [threshold](../README.md) and [traversal](../fold/README.md) profiles prove more about less: they fix the shape of one kind of function and compare it with a policy. EH02 is for the other case, where there are too many programs to have a policy for each, and where the question is only what a program can touch.

[Humboldt](https://github.com/KirtusJ/Humboldt) uses it for everything it runs, and [Humboldt OS](https://github.com/KirtusJ/Humboldt/tree/main/os) for its kernel, its drivers and all of its programs. The receiver there is a Humboldt program of 1,432 bytes and gives the same verdicts as [`check.rs`](check.rs).

## Check a program

```sh
rustc --edition 2021 -O check.rs -o check
./check < sum.bin
```

Status 0 means accepted. Status 1 means not accepted, and the first offset that breaks a rule is named. Status 2 means trouble with the input. No function here loads or runs a program.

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

**Registers.** r15 is the start of the memory and only allowed inside addresses. rsp is only used by calls and returns. r14 holds the steps left and changes only by counting. Every write to rcx and rbx has 32 bits, which clears the upper half. The other eleven are free.

**Addresses.** Always `[r15 + i + d]`, where i is rcx, rbx or nothing, and d one signed byte or a number from 0 to 2^31 - 1. So an address lies between 128 bytes before the memory and 6 GiB behind its start, whatever was computed before. A wrong branch, or one the processor only guessed, cannot form another.

**Counting.** `49 83 ee kk 0f 82 dd dd dd dd` takes k from 1 to 127 steps and leaves to STOP when none are left. `40 b8` and a number of four bytes may stand before it. A jump backward and a call must land on such a place. Between two of them code runs forward only, and the receiver adds up the longest way over every jump. More than 32,000 bytes are refused.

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
| one register | `d3` /1 /4 /5 /7, `f7` /2 /3 /6 /7, `0f 90-9f`, `0f c8-cf`, `99` |
| memory | `8b 89 88`, `66 89`, `0f b6 b7`, `c6` /0, `80` /7, `f3 0f 6f 7f` |
| address only | `8d` with an index byte. It touches no memory |
| vectors | `66 0f 74 ef 6e 70 d7` |

## What the host has to do

Reserve the range of an address without access and open the parts the program uses. Set r14, and clear the upper halves of rcx and rbx. Give calls a stack of their own with protection at its end. Catch the faults of memory and division. Keep the code and all writable memory apart. Then ask the receiver, and enter the exact bytes it accepted.

The verdict is worth no more than this list. A host that maps something else into the range hands it to the program.

## Checks

`python3 -BI test.py` needs `rustc` and [Unicorn](https://pypi.org/project/unicorn/). Five programs have to be accepted and 28 that break one rule each have to be refused. Then every byte of `sum.bin` is changed into every other value: 13,005 programs, of which 2,428 are still accepted. Each of these ran six times from random registers in Unicorn. All 14,568 runs ended, and none touched anything outside its cell and its stack.

In Humboldt's own tests this receiver and the one written in Humboldt agree on 89,653,248 combinations of prefix, operation and operands and on 5,000,000 altered programs. Capstone confirms the 143,303 forms they accept.

Both receivers, the rules and the tests have one author. A misunderstanding they share would not show up here. The rules are stricter than those of their predecessor EH01, since a [review](https://github.com/KirtusJ/Humboldt/blob/main/acr/04_Reviews.md) showed code there that ran five million additions without a step.
