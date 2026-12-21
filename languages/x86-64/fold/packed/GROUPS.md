# Bounded instruction sequences for P64

[Origin of the question](CONTROL.md#result) · [Existing layout](README.md#static-obligations)

The tuned Rust control uses BMI2 and processes four inputs per main iteration. The existing baseline remains usable on older machines. This separate experiment asks whether a receiver can check a *family* of instruction sequences, preserve a proof across the family, and recover the measured cost on one supported processor.

## Receiver commitments

* A binary parameter k selects 2 through 8 consecutive transitions in one block. Reject every other value. Each scale is one concrete instruction sequence per ABI, derived from the same byte grammar. Verify both loop displacements and all read offsets. Reject all trailing material.
* Use the existing P64 representation, immutable FT01 evidence and state order. Do not mask arbitrary caller tables into validity. A table giving the wrong event for a row must fail the semantic check even if it passes the structural type.
* For each input, load an unsigned index, use SHRX on exactly one 64-bit table row, extract bit 6 using BT and increment the count via ADC. The reserved low bits are zero in **every** field. The shift reads only the low six bits. No event flag or unrelated high bit can change the next selector. SHRX leaves flags alone. BT replaces the carry before ADC on every iteration.
* While at least k bytes remain, visit offsets 0 through k−1 and advance the pointer by k only at the end of the block. Subtract k from the remaining length. Process the last 0 through k−1 bytes individually. No read is allowed for a zero length. Count and final state keep the existing return convention.
* Distinguish checking data on any host, permission to execute a linked symbol, and an indication of BMI2 support. Capability acquisition must fail on an unsupported machine. A request for this family must never quietly authorize another image. Do not execute submitted bytes. Testing on a particular host assumes feature stability across execution and migration.

The [Intel instruction manuals](https://www.intel.com/content/www/us/en/developer/articles/technical/intel-sdm.html), [SHRX encoding](https://www.felixcloutier.com/x86/sarx:shlx:shrx), [Windows x64 calling convention](https://learn.microsoft.com/en-us/cpp/build/x64-calling-convention), [System V ABI](https://gitlab.com/x86-psABIs/x86-64-ABI) and [Rust feature detection](https://doc.rust-lang.org/std/macro.is_x86_feature_detected.html) define the boundaries to check. Use volatile registers only. Runtime detection cannot restore portability to a caller already compiled for the native host.

## Decision before measurement

First establish exact decoding, all data obligations, the block and residual trace law, mutation refusals and agreement with the bytewise path in actual supported fixed calls. Check short and partial blocks, every state and input, including input byte 255, both ABIs and all policy rows. Keep unsupported-emulator failures separate from real processor outcomes. A mismatch in any required property blocks a performance claim.

Time k=4 only. Choose this width because it is the direct structural counterpart of the stronger control. Do not select a winning width after timing. Use the five previously measured workloads and all four widths. Retain the previous four-way host and arithmetic context as background, not as fresh samples. For the primary host-native comparison use the same safe bounded Rust 64 control, generic P64 linked leaf, the k=4 linked leaf and ER01. Use the order 0 1 3 2 with labels rotated modulo four for 16 rounds. Retain public checked dispatch costs. Use the earlier repetitions and warmup. Require at least 12 of 16 paired wins and a median ratio below one against bounded Rust on **every** whole input to claim a consistent gain. Report cases of parity, overhead, and lack of support. Only the performance executable may assume this particular host. Keep a separate baseline build for functional tests.
