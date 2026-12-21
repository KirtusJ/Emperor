# Timing protocol for the packed layouts

[Design](STUDY.md) · [Counting semantics](../applications/utf8/REQUIREMENT.md) · [Prior register comparison](../applications/utf8/MEASUREMENT.md)

This is a descriptive, paired experiment on one host. The question is whether the extra read is worth its cost on these inputs. It does not test attacks on caches, large work sets, code generated from unreviewed input, a trained predictor or a distributed population of hosts.

## Data fixed before timing

The external files are [Unicode Emoji 17](https://www.unicode.org/Public/17.0.0/emoji/emoji-test.txt) and [W3C Japanese text layout](https://www.w3.org/TR/2020/NOTE-jlreq-20200811/). Keep the exact files, including markup. The following columns give the name, bytes, replacement scalar count from an independent Python decoder, and SHA-256.

```text
emoji 669326 623275 1d8a944f88d7952f7ef7c5167fef3c67995bcae24543949710231b03a201acda
layout 2318308 1974996 cfb1def5bf1594d59080a26d8d03c2670bb3116490ab57ef6e131b166a7c832f
ascii 1048576 1048576 17b08269fd437b655d318c05c440dbab79afec7f92c056472a59a8d7208ce389
random 1048576 993228 03e7849b6f19f50ec1b8b4c09e61c4618b9140a8919145ce4a341f58fadc4058
late 1048576 393216 279887d37022ab3f84bdb2e853cde05327ff63f528025be02fe6094616ee379d
```

The last three cases are 1 MiB each. Use byte `6b` repeated, bytes from the high eight bits of successive 32-bit values `x = 1664525*x + 1013904223` beginning with `x = 0x3cad5261` before the first update, and `f0 90 80 80 f4 8f 80 2e` repeated. The earlier study used all five inputs. Results here are follow-up measurements, with no claim of held-out data.

## Treatments

Use the locally native ABI. Keep checked overflow, optimization, the default target features, identical process and immutable data. Use x86-64 only. No profile feedback.

| Number | Implementation |
|---:|---|
| 0 | P32 with verified binding, 1 KiB |
| 1 | P64 with verified binding, 2 KiB |
| 2 | Safe Rust, equivalent P32 words |
| 3 | Safe Rust, equivalent P64 words |
| 4 | Safe Rust, 2 KiB with unscaled successors and explicit multiplication by eight, event bit still in position 6 |
| 5 | ER01 register body from the earlier study |
| 6 | Safe Rust, prepared 4 KiB state-major matrix |
| 7 | Safe Rust with explicit branches |

Use widths of one byte, 32 bytes, 4,096 bytes and one whole buffer. Preserve carry at every boundary, require the same final count and carry, and time the public bound cursor for P32 and P64. Retain its range checks. Rust controls use typed arrays and a carry and count checked at each boundary. Treat differences in wrapper work as part of this comparison. Time the standard library bulk conversion separately. It has no matching streaming API and may allocate on errors.

## Measurement and decision

Use a checked result before timing and one warm pass per treatment. For each case and width use a [balanced order](https://statpages.info/latinsq.html) with the first row `0 1 7 2 6 3 5 4`. Rotate labels by one modulo eight per round. Repeat the eight rows twice. This balances each position and ordered neighbor pair within rows. It cannot remove temperature drift, background tasks or effects between rows. Time at least 1 MiB of work per measurement, including a result check and compiler barriers. Record all 16 rows without trimming. Measure generation, structural typing and checked binding construction separately. Exclude disk I/O, linking and optional Lean replay from hot-loop time.

Use nanoseconds per input byte. Define a paired win as strictly lower elapsed time for the same input, width, round and repetition count. Report the median of paired ratios and win counts. The primary comparison is each packed path against its safe Rust counterpart for each whole file. The claim of a consistent gain requires a ratio below one on **every** input and at least 12 strict wins in each set of 16. Report comparisons with ER01 and the 4 KiB matrix, all other treatments and other widths separately. No substitution of a better comparator or chunk size after viewing measurements. Do not attribute a speed change to the absence of a scale operation unless the matching-width control and emitted instructions support that attribution. If a run fails validation, keep the reason, repair the test or implementation, and identify the rerun.
