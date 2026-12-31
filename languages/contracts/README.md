# Emperor · Functions with a contract

CN01 is a profile for single functions of any shape, written by any tool, with an interface of their own. A receiver gets a module: machine code for x86-64 or ARM64, a contract for each function, and reasons. From these bytes alone it decides whether every function, called as its contract says,

1. reads and writes only the memory its contract names and its own part of the stack,
2. runs only the instructions that were looked at, and calls only functions of the module that come before it,
3. gives back the registers and the stack pointer that belong to its caller,
4. keeps what it promises about its result,
5. ends, where the module says so.

It says **nothing about whether the answer is right**. The [threshold](../x86-64/README.md) and [traversal](../x86-64/fold/README.md) profiles prove that for the few shapes they know. This profile knows no shapes. It is for functions that are too many and too different for that, and where the question is whether they can do harm.

[Canary](https://github.com/KirtusJ/Canary) is the language that rests on it. Its version 0.1 uses CN01. Version 0.2, an alpha, writes modules of another form, CN02, whose rules are [in Canary](https://github.com/KirtusJ/Canary/tree/main/rules).

## What kind of language this is

There is no compiler, no translation and no interpreter between what is checked and what runs. The bytes in the module are the function. The receiver is an **analyzer**: it answers yes or no, and changes nothing. Only the distances of calls are filled in later, when the functions have their places, and it checks that nothing but calls asks for that.

The contract with Emperor is explicit: the five files here are the profile, and Canary uses the same bytes. Its tests compare them with the [fingerprints](files.sha256).

## Check a module

```sh
rustc --edition 2021 -O receiver.rs -o receiver
./receiver < sum.canary
```

Status 0 means accepted. Status 1 means not accepted, and names the function, the rule and the place. Status 2 means trouble with the input. Nothing here loads or runs a function.

[`sum.canary`](sum.canary) adds the numbers of a list, [`sum-arm64.canary`](sum-arm64.canary) does the same for ARM64. Both were written by a C compiler. The profile does not know that and does not care.

## The rules

| | |
|---|---|
| [`check.rs`](check.rs) | the rules, each with a comment |
| [`sum.rs`](sum.rs) | sums of names, with numbers of 128 bits that never overflow unnoticed |
| [`x86.rs`](x86.rs) | what each instruction of x86-64 does, as far as the rules are concerned |
| [`arm.rs`](arm.rs) | the same for ARM64 |
| [`module.rs`](module.rs) | the file, its fingerprint, and the reasons that are stored in it |

**What is known.** A value in a register is a sum of names, equal to it modulo 2^64. A name stands for a number that exists: an argument, a length, something read from memory. What is known about names is a list of sums that are not negative.

**One way to show something.** Where something has to hold, the module carries a reason: which facts, taken how often, add up to it. The receiver adds. It does not search, guess or believe. This is the only place where anything is shown.

**One pass.** It goes through the code from the start and from each place a jump arrives at. Such a place says what is known there, and every jump to it has to show that. Between two ways only the byte that stops the program may stand.

**Instructions.** One that is not in the table does not exist, and one that is there is read completely or not at all. There is no jump to an address from a register or a table, no system call, and nothing that changes the state of the system. On ARM64 the register x18 is left alone.

**Shared memory** can only be touched by aligned pieces of up to 8 bytes and by indivisible instructions.

**The end.** Every place a jump arrives at can name numbers that are not negative. On every way from one to the next, one of them gets smaller and those before it do not get larger.

The [format](https://github.com/KirtusJ/Canary/blob/main/docs/format.md) of the file is described in Canary, and so is a [proof in Lean](https://github.com/KirtusJ/Canary/blob/main/proof/Canary.lean) of the main rules for a smaller processor: whatever the module says about its reasons, accepted code stays inside its memory.

## What the caller has to do

Keep the contract: the addresses are right and aligned to the size of an element, the memory is as long as it says, and what is not shared is not written by anybody else meanwhile. Provide as much stack as the module says. Have the features of the processor it names. Bring the checked bytes to the processor unchanged. The verdict is worth no more than this list.

Interrupts and Windows may write below the stack pointer. The receiver has a second question for them, `check_bare`.

## Checks

`python3 -BI test.py` needs `rustc` and [Unicorn](https://pypi.org/project/unicorn/). It takes two minutes. Every single changed bit of both examples is refused. Then every byte of the machine code of `sum.canary` becomes every other value, with a new fingerprint: 34,935 programs, of which 2,565 are still accepted. They run 17,955 times in Unicorn with lists of 0 to 100 numbers. All stay inside their list and their stack, and all come back.

This test found something that others had missed: `cmppd` with a comparison number whose upper bits the manual reserves. Processors ignore them, Unicorn does not, and the profile now refuses them.

[Canary's own tests](https://github.com/KirtusJ/Canary/tree/main/tests) compare the readers with real processors, Capstone and LLVM, and break one rule at a time to see whether the tests notice.

The profile, its tests and the proof have one author. Nobody else has reviewed them yet.
