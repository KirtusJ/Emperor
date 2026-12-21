# Unsigned thresholds under two calling conventions

This experimental profile uses ordinary, complete x86-64 instruction bytes. A receiver selects **both** a calling convention and an inclusive unsigned 32-bit limit `k`. No byte in the program gets to set the policy. There is no header, container or interpretation of a comment. The program has one argument, the unsigned 32-bit value `x` in the specified register.

## Shapes

Accept only an exact [shape](shapes.txt) for the selected convention. In that table `R` is the ModR/M byte of the comparison. The operand `ib` is one byte sign-extended to 32 bits. The operand `id` is an unsigned little-endian four-byte word. Read either result as an unsigned integer `c`. A wide encoding is allowed even when a short encoding would fit. No instruction prefixes, alignments or trailing bytes are permitted.

Use an exclusive cutoff `t` in the integer interval [0, 2³²]. For successful normal execution the result is exactly 1 when `x < t`, otherwise 0. For the inclusive row `t = c + 1`. For the other two rows `t = c`. In particular the short field 80h gives FFFFFF80h. Adding one to FFFFFFFFh in the specification gives 2³².

## Decision

* **Outside** means no complete match under either convention.
* **Wrong convention** means the complete shape uses only the other argument register. Check this before comparing bounds, even for a constant predicate. This is a structural refusal, not evidence of a distinguishing input.
* **Mismatch** means `t ≠ k + 1` on the selected convention. Report the least witness `x = min(t, k + 1)` with actual and expected values. It fits in 32 bits because the cutoffs differ. At every smaller input both tests are true.
* **Accepted** requires `t = k + 1`. For `k = 2³² − 1` only the inclusive rule with `c = 2³² − 1` works.

## Machine contract

At normal entry, assume 64-bit execution, ordinary immutable instruction fetch, readable stack top at RSP with the valid eight-byte return address of the caller, and a normal near return. Assume a conforming caller, available memory, no stack wrap, faults, interrupts or exceptional transfers. All other general register contents, upper bits of the input register, and arithmetic flags on entry are arbitrary within that convention.

Full RAX must contain 0 or 1. General registers other than RAX and RSP and ordinary data memory retain their entry values. RSP advances by eight and execution returns to that original address. The arithmetic flags on exit are unspecified. This is stronger than the ABI requirements for a 32-bit result and caller-saved registers. The Windows caller reserves four home slots which these programs do not use. These rules do not check a caller, executable mapping, unwind information, control-flow protection, shadow stack state, concurrent changes, instruction timing or speculative execution.

The System V subset has the same accepted bytes, limits and disagreement witnesses as [SP01](../README.md). Its original interface maps wrong-convention bytes to outside. No SP01 packet is reinterpreted as a different convention.

## Grounds

See the [AMD64 psABI](https://gitlab.com/x86-psABIs/x86-64-ABI/-/blob/master/x86-64-ABI/low-level-sys-info.tex) on parameter passing and registers and [Microsoft's x64 calling convention](https://learn.microsoft.com/en-us/cpp/build/x64-calling-convention) on integer argument positions and stack space. Intel's [SDM](https://www.intel.com/content/www/us/en/developer/articles/technical/intel-sdm.html) defines the register effects. In revision 093 see [32-bit writes](https://cdrdv2-public.intel.com/929351/253665-093-sdm-vol-1.pdf#page=77), [CMP](https://cdrdv2-public.intel.com/929353/253666-093-sdm-vol-2a.pdf#page=279), [XOR](https://cdrdv2-public.intel.com/929356/334569-093-sdm-vol-2d.pdf#page=43) and [NEG, RET, SBB and SETcc](https://cdrdv2-public.intel.com/929354/253667-093-sdm-vol-2b.pdf). For the two SET forms a 32-bit clear before the comparison matters because the conditional set writes AL only. Subtracting EAX from itself with borrow produces zero or FFFFFFFFh independently of the old EAX. Negating that 32-bit result produces the required Boolean.
