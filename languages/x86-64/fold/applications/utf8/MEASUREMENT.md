# Counter comparison design

The measured quantity is elapsed time on the same host for a count of Unicode scalar values under replacement, retaining a leading U+FEFF. Read the [question](REQUIREMENT.md) before interpreting speed. A fast count of non-continuation bytes on valid strings, a UTF-8 validator or a count of grapheme clusters answers a different question.

## Cases

Use raw file bytes from [Unicode 17 emoji tests](https://www.unicode.org/Public/17.0.0/emoji/emoji-test.txt) and [W3C Japanese text layout](https://www.w3.org/TR/2020/NOTE-jlreq-20200811/), retaining comments, markup and line endings. Also use 1 MiB each of repeated ASCII, uniform bytes from a fixed reproducible generator, and prefixes that fail on a later continuation. The latter interleave a valid four-byte scalar and a late broken prefix. Generate and verify all inputs before timing. Report file hashes separately. The public files are observations about two files, no inference to a text population.

## Paths and costs

- Use the statically linked ER01 image of the local calling convention. Check both linked functions, types, and complete transition agreement before traversing any measurements.
- Compare the same packed result with two Rust implementations. One branches on the policy. One uses a prepared 4 KiB per-state byte table of 16-bit entries. It spends an additional data-dependent access per byte. Time table preparation separately.
- Include the standard library's `String::from_utf8_lossy(data).chars().count()` for the bulk result. This path can allocate on errors, makes no carry available, and may use a fast validation path. No direct streaming replacement claim.
- Record type checking, certificate construction, verification and static table construction as independent in-process calls. Do not bill them to every traversal. Do not treat bulk kernel measurements as file I/O or as the time of the [replaying desktop reader](count.rs). No calls to dynamic code or untrusted binaries.

Include all measured cases, including losses. Use optimization, explicit overflow checks, no profiling dispatch or tuning on the timed cases. Consume outputs through compiler barriers and check each. Use one warm-up per path, then a balanced four-treatment order repeated three times for 12 rounds. Each sample must process at least 2 MiB. Report median nanoseconds per byte, the paired distribution against both Rust stream implementations, sample size, toolchain and machine. Include raw observations. These are descriptive repetitions in one process on a shared machine. They support neither general speed rankings nor constant-time or real-time assurances.

The exploratory data are public and were inspected when choosing the workload. This plan precedes measurements, not application design. Compare against the separate [valid-input shortcut](BASELINE.md) for correctness only.
