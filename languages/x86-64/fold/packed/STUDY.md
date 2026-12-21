# A read-only table for a verified byte counter

## Question

On the [Unicode replacement counter](../applications/utf8/REQUIREMENT.md) a branchless register program lost every timed comparison to the 4 KiB matrix. Can an immutable data argument shorten the dependency from one byte to the next enough to justify another memory contract? Can a different receiver adopt the same rule by specifying just its policy?

The scope is **scalar counting on nonsecret input**. A byte-dependent address discloses information through the cache. The data argument broadens the trusted interface. Refuse this design when that disclosure or the additional read is unacceptable. Keep the [register profile](../REGISTER.md) separate.

## Grounding and proposed rule

[Shift-based DFAs](https://gist.github.com/pervognsen/218ea17743e1442e59bb60d29b1aa725) describe selecting the row by input and using variable shifts for the state dependency. [Hansen](https://blogs.perl.org/users/chansen/2026/04/faster-utf-8-validation.html) discusses this approach for UTF-8 validation. Here the policy has an event bit and exact totals for every prefix. [simdutf](https://github.com/simdutf/simdutf) supplies relevant production baselines for its own validation and counting contracts. Counts assuming valid input do not settle our replacement case. No priority claim is made for shift-based dispatch.

Two explicit formats for at most eight states are under consideration. The caller supplies a separate immutable array and the scalar leaf takes four arguments. Use a selector supplied by the receiver. No probe-and-fallback on malformed input.

* **P32** uses 256 little-endian words of four bytes. Each has eight nibbles holding the successor in the low three bits and the event in bit three. Multiply the state by four for the shift.
* **P64** uses 256 little-endian words of eight bytes. A field is a byte. Bits 3 through 5 hold the successor and bit 6 the event. Other bits must be zero. The low six bits of a shifted row give the next shift count directly. No unbounded pointer arithmetic is authorized.

Use the [Intel reference](https://www.intel.com/content/www/us/en/developer/articles/technical/intel-sdm.html) for shift masks, carry and zero extension, the [Windows x64 convention](https://learn.microsoft.com/en-us/cpp/build/x64-calling-convention) and [System V ABI](https://gitlab.com/x86-psABIs/x86-64-ABI) for argument and register constraints. Keep executable bytes separate from lookup data. A safe wrapper should take a byte slice, keep the exact verified table, and refer only to statically linked reviewed symbols. No raw addresses from the requester. Host code, linking, ABI, memory, and the [immutability conditions of Rust](https://doc.rust-lang.org/stable/reference/behavior-considered-undefined.html) remain assumptions.

## Admission and reuse

1. Keep the current FT01 policy format and its accepted bytes. Require a new explicit data capability. A program passing the shape check can still implement the wrong policy. Check every live transition and the canonical unused fields separately. Retain the exact calling convention, bytes, table and policy.
2. Use independently implemented rule decoding, an optional kernel route, actual processor checks on the fixed linked leaves, and trace comparisons on both ABIs. Exercise empty input with a nonzero seed, noncanonical unused data, wrong layout and stale bindings. Record the trusted parts that survive even if all these checks pass.
3. An independent contributor has been invited to specify a previously unseen use. Keep the proposal unread until both formats, acceptance rules and replay paths are committed. If it does not fit, report the refusal. Do not change the task to rescue the result. Record time from opening to the first checked response, failures, code churn by layer and the additional work for an external comparison. Elapsed session time includes tool waits and parallel work and cannot measure human labor.
4. Report a policy-specific minimum only if separately established. Test the lower bound claim with the [feedback model](https://github.com/KirtusJ/Splendida/blob/8d1b0e8aea9a5a9833d5e5695ffedefc65f701a2/docs/states.md). Separately track the costs of a first extension and an additional application.

## Performance comparison

Retain the [five inputs](../applications/utf8/MEASUREMENT.md). Add tests with fixed chunks of 1, 32 and 4096 bytes alongside whole buffers. Compare the two new linked leaves with the old register leaf, existing policy matrix, independent branch code and safe Rust implementations with both layouts. Include a 2 KiB control with an explicit multiply by eight and the same field width as P64. Inspect generated instructions before attributing an effect to that multiply. The comparison between P32 and P64 also changes the footprint, encoding and operand width. Measure the standard library bulk path separately where semantics fit. Report code and data bytes.

Before timing, validate the full results outside the hot loop. Fix the runner's balanced order, repeat count, input hashes and loss criterion in a committed protocol. Report per-input comparisons including losses. Record validation and one-time setup separately. No claim of universal performance, constant time or formal refinement of production code.
