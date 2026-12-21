# Compiler and pair denominators

[Sampling plan](../PLAN.md) · [Pair rules](../PAIRS.md) · [Frozen cells](cells.tsv) · [Source and argument generation](design.py)

No compiler output was consulted in preparing this table for the measurement. Prior experience with x86-64 compilers and with other threshold examples influenced the choice of profile. The profile and both measurement plans were recorded separately ahead of this table. Reproduce it with `python3 -IBSO design.py`. The 456-row manifest and the Python generator were written separately.

## Source conventions

The unsigned C input and result use `unsigned int`. The literal has the `u` suffix. For the signed control only the input and comparison literal change to `int`. On these targets both widths are 32. The matching Rust functions have C linkage and use 32-bit inputs of the corresponding signedness and a `u32` result. Each returns one Boolean converted to the result type. The 24 signed controls are compared with the unsigned **10** policy to detect an unintended acceptance. Their source interpretation differs at negative signed inputs. No unsigned policy denotes `x < 0`. The manifest records −1 for that source description and does not cast it to a word.

Use one source file and one object per cell, with no linking, running or code selection. Select only the fixed [Clang optimization levels](https://clang.llvm.org/docs/CommandGuide/clang.html#code-generation-options) or the corresponding [Rust opt-level argument](https://doc.rust-lang.org/rustc/codegen-options/index.html#opt-level). Other compiler defaults may differ. The [Rust freestanding target](https://doc.rust-lang.org/rustc/platform-support/x86_64-unknown-none.html) and Linux share the selected argument register, without assuming equal platform semantics.

## Object observation

For [ELF](https://gabi.xinuos.com/elf/05-symtab.html), use a little-endian x86-64 relocatable object and the unique defined `STT_FUNC` symbol `f`. Require zero section offset, an executable code section and a positive extent within that section. For [AMD64 COFF](https://learn.microsoft.com/en-us/windows/win32/debug/pe-format) require the unique defined external function `f` at offset zero in an executable code section and take the whole raw section. Reject any unresolved code-section relocation conservatively. Preserve the existence and recorded sizes of unwind sections as separate observations. Do not trim padding, search for a return opcode, normalize instructions, or execute an observed object. Failure to measure is an outcome.

## Independent count

For one convention there are 12 tool/level combinations. Each contributes 17 unsigned descriptions after dropping only the empty predicate. The three inclusive limits 0, 127 and 2³¹−1 occur twice per combination. Eleven limits occur once. The equal pairs per convention therefore number `3 × 276 + 11 × 66 = 1,554`. The neighboring groups include five double/single pairs and three single/single pairs. Those contribute `5 × 24 × 12 + 3 × 12 × 12 = 1,872`. Zero and the largest word are not neighbors. This gives 3,108 equal and 3,744 adjacent pairs overall. No compiler result changes those denominators.

The primary static decision concerns all 432 unsigned cells, including unsupported and unrepresentable cases. For every measured and resolvable body, record the structural decision under both conventions. If a representable limit exists, apply the profile at that limit. For constant false report recognition separately from the impossibility of an inclusive policy. Signed controls remain separate. No row is a performance observation.
