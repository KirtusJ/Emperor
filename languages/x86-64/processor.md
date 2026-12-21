# Processor comparison

Two implementations can agree because they share a misunderstanding of the processor. Test how the target actually handles the arithmetic, including a case that must disagree.

[processor.rs](processor.rs) is a separate, trusted test program. It accepts no files, parameters, submitted bytes or instruction strings. A local build statically incorporates the reviewed controls using [Rust inline assembly](https://doc.rust-lang.org/reference/inline-assembly.html). The normal checker and assistant never link this test. To repeat it on an x86-64 Windows or Linux host, review the code, then run the following from this directory.

```sh
rustc --edition 2021 -Dwarnings -O processor.rs -o control
./control
```

## Observations

The Windows run used Rust 1.100.1 on an Intel Core i5-10210U. Sixteen unsigned limits include 0, 10, both sides of each sign-extension transition, the high-bit transition and the greatest possible value. Across these limits there are 68 combinations of condition and immediate representation. For each we tested eight boundary entries and 4,096 seeded inputs, including varied high RDI bits. For each input the initial RAX was zero, all ones or a varying word.

| Control | Observed |
|---|---|
| Full RAX against unsigned comparison | 837,216 body evaluations matched |
| A separate fixed leaf with a System V call and normal return at limit 10 | 4,104 results matched |
| Signed comparison at unsigned input 4,294,967,295 | Returned 1 instead of 0, as required of the negative control |

The body evaluations use ordinary instruction mnemonics except for the immediate width of CMP, which is fixed explicitly. The separate call uses a 64-bit test argument to exercise the high half of RDI and reads the full return register. These controls do not link, load or run a received proposal.

## Limits

The counts are evaluations, including repeated values, on one reported host. This is sampled evidence about instruction behavior. It is neither an exhaustive input sweep nor a proof that the toolchain, machine, ABI, calling site, memory permissions, firmware or optional checker implementation conforms to a specification. In particular, the inline tests omit RET. Only the separate leaf exercises ordinary call and return. The independent register disagreement in [the emulator](emulate.py) remains relevant to cross-platform use.
