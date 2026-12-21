# Stronger Rust control

[Initial comparison](RESULTS.md) · [Workloads and schedule](MEASUREMENT.md)

This follow-up is motivated by the initial output. The claim under test is whether each matching-width advantage survives both an equally strong arithmetic bound and host-specific instruction selection. No use of held-out inputs is claimed.

## Single arithmetic change

Only in the three Rust shift loops, define a second counter addition using [wrapping_add](https://doc.rust-lang.org/std/primitive.u32.html#method.wrapping_add). The increment is either 0 or 1, the local count starts at zero, and the caller checks that the chunk fits in `u32`. Before addition i, at most i−1 events have occurred. Hence the mathematical sum is at most i and i is at most 2³²−1. There is no reachable wrap on these calls. Keep all length, state and total checks on the same path. No unchecked access or global removal of [overflow checking](https://doc.rust-lang.org/rustc/codegen-options/index.html#overflow-checks).

Compare four complete runs in the following order. Keep default optimization, overflow checks and otherwise the [same protocol](MEASUREMENT.md). Use one release build per condition.

1. Initial addition with generic target, independent repeat.
2. Bounded addition with generic target.
3. Bounded addition with [native target](https://doc.rust-lang.org/rustc/codegen-options/index.html#target-cpu).
4. Initial addition with native target.

Each run includes its own two linked leaves and its own Rust controls in balanced order. Use each condition's paired comparisons internally. The native configuration is a separate, machine-specific context. Avoid treating differences across processes as a controlled causal estimate. The standard library comes prebuilt.

For each layout retain the original decision criterion of at least 12 strict wins in 16 with median time ratio below one for every whole buffer, now required in **each of the four runs**. Keep all failures and all widths. Check the generated loops for the overflow branch and host-specific instructions. Publish full data for each run. No claim of superiority beyond the tested conditions.

## Result

Neither layout met the four-run requirement. The [summary and raw runs](CONTROLS.md) include every width. Whole-buffer results are below. The ratio divides linked elapsed time by matching safe Rust time. A ratio above one favors Rust.

| Target | Addition | P32 wins / 80 | P32 ratio range | P64 wins / 80 | P64 ratio range |
|---|---|---:|---:|---:|---:|
| Generic | Ordinary | 76 | 0.891–0.914 | 79 | 0.858–0.864 |
| Generic | Bounded | 25 | 1.003–1.021 | 80 | 0.862–0.867 |
| Native | Bounded | 0 | 1.258–1.278 | 0 | 1.823–1.839 |
| Native | Ordinary | 78 | 0.895–0.914 | 0 | 1.170–1.193 |

These are ranges of five per-input medians. Capstone 5.0.7 decoded the Windows executables. All three linked bodies matched the fixed bytes each time. The generic ordinary 64-bit Rust loop used a variable shift through CL and an overflow branch. The generic bounded loop processed two bytes per main iteration without that branch. The host supported BMI2. Both native comparisons used SHRX with a memory operand, with one and four main-loop bytes respectively for ordinary and bounded sums. Changes in unrolling and scheduling prevent assigning the entire difference to a single instruction.

The practical choice depends on the receiver. For counting with a known target and no need to carry policy evidence, the tuned Rust implementation is a strong alternative. The added service of the fixed bodies is inspection against exact instruction bytes, packed rows and an explicit receiver policy. Its value depends on whether those are required and whether the memory observations are acceptable.

## Reproduce

The [plan](https://github.com/KirtusJ/Emperor/blob/84b560d659b6f43b0bbaf2297fa14612b779687e/languages/x86-64/fold/packed/CONTROL.md) preceded these four builds. Use the [replay procedure](RESULTS.md#repeat) in a clean temporary build directory per target. Keep `-C overflow-checks=yes` everywhere. For the native target, add `-C target-cpu=native` to the build function **before building all three libraries and the runner**. A native build is specific to its host. Add `--cfg bounded` only to the runner build for the bounded runs. Validate all four binaries with `--check`, then run `--time` in the order above. In the original run, all four were built before the first timed invocation. Use `analyze.py --fenced FILE.csv` for current P32F and P64F runs. The archived P32 and P64 data require `analyze.py FILE.csv`. To reproduce the recorded comparison run `python3 -IBSO controls.py` against the included CSVs. The script refuses an incomplete run.

The original generic program before the arithmetic switch is [archived here](https://github.com/KirtusJ/Emperor/blob/84b560d659b6f43b0bbaf2297fa14612b779687e/languages/x86-64/fold/packed/measure.rs).
