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
