# A receiver experiment across two ABIs

The [profile](SPEC.md) is fixed before this comparison. Measure how often real tools happen to emit a whole accepted program, and whether some semantically good programs are missed. The [blind controls](controls.tsv) record judgments on inert bytes for `k = 10` made before choosing the profile. Y is an expectation about the whole semantic contract. N means there is a violating entry state. Neither label presupposes a checker verdict.

## Primary measures

1. Cross the 18 frozen inputs with both conventions. Report semantic expectation, structural decision and, where applicable, the smallest disagreement. An unsupported implementation is not thereby incorrect. Include a mismatched convention whose predicate is constant and has no failing input.
2. Check sign extension, every short immediate, selected wide boundaries including 0, 127, 128, FFFFFF7Fh, FFFFFF80h and FFFFFFFFh, overlap of short and wide spellings, mutations, truncations, prefix and suffix noise, both correct and incorrect conventions. Compare independent directions of inference and construction. Auditing an abstraction, checking the byte grammar and running examples are separate claims.
3. Check the [processor observations](../../../review/proof-boundaries.md) separately on fixed, statically incorporated test controls. No input file is invoked. Require distinguishing controls for a wrong register, excess result bits, a changed non-result register and an unintended memory write. A clean final snapshot does not exclude transient writes.

## Compiler census

Before invoking the two compilers, freeze 432 cells. One unit contains one function `f` with C linkage from a 32-bit unsigned word to a 32-bit unsigned word. Return the Boolean comparison converted to that word. Use header-free C and no-std Rust 2021, respectively. No optimization flags other than the selected level, no processor selection, no code-generation tuning. Compile objects without linking or running.

| Factor | Values |
|---|---|
| Predicate | `x < C` and `x <= C` |
| Constant C | 0, 1, 10, 127, 128, 4064, 2147483647, 2147483648, 4294967295 |
| Level | 0, 1, 2, 3, s, z |
| C | Clang on x86_64-pc-windows-gnu and x86_64-unknown-linux-gnu |
| Rust | rustc on x86_64-pc-windows-gnu and x86_64-unknown-none |

For `x < C` use `k = C − 1` if representable. Retain `x < 0` as a constant-false control outside the set of receiver policies. Group the two constant predicates, the two predicates selecting only zero, and the rest separately. Count every compile failure, missing symbol, unmeasurable extent, relocation and refusal. Never silently shrink the denominator. Repeat the check with the convention reversed. Compile `i32 <= 10` separately as a signed negative control with each tool, target and level. Exclude these 24 from the 432. A signed predicate at that threshold differs at FFFFFFFFh.

Require one function symbol at offset zero in its executable section. In ELF use its recorded positive [STT_FUNC size](https://gabi.xinuos.com/elf/05-symtab.html). For [COFF objects](https://learn.microsoft.com/en-us/windows/win32/debug/pe-format) use the full raw code section, and record any unwind sections separately. This is a different observable. Neither the section alignment nor the rule for rounding PE images supplies a COFF function size. Do not infer either extent from a return byte, discard tail bytes, use a guessed padding adjustment or compare these two lengths as a compiler ranking. An appended byte after an otherwise accepted program must cause refusal. A relocatable body with unresolved references does not qualify.

The two System V targets differ, including red-zone policy. The tools can share LLVM and each source has just one function. These are fixed trials, neither an estimate of general compiler coverage nor an optimizer contest. If equivalent implementations are already simpler to produce with existing tools, report that. Widen the language only if an actual use case warrants additional trusted logic.
