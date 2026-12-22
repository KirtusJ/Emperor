# The cost of a checked program change

For the measured scanners, **keep a Rust worker resident and check new data**. Native replacement avoided a rebuild on each edit and made the largest scans modestly faster. Both advantages depend on the alternative. A resident data worker also needs no rebuild. The extra native machinery did not earn a material advantage on the predeclared size test.

These are measurements from one interactive Windows machine on 22 December 2026. [Check the stored records](#replay) offline, or read the [host contract](../README.md) before running any program.

## From a request to a working revision

The first trial gave the assistant a behavioral specification and asked it to fill a 16-cell transition matrix. The software produced the implementation. Each backend received ten requests, with the backend hidden from the assistant. All 50 passed on the first answer. There were five base problems with recodings, so this was a low ceiling for assessing authoring skill.

We then replayed each of the same 50 answers on **all five** backends. The paired local median includes parsing, generation, admission, build and process work where applicable, transport and checking the scans. The last column adds each recorded assistant duration to the corresponding local replay before taking the median. It is an estimate. The live column comes from different calls.

| Path | Observed live median, s | Same-answer local median, ms | Estimated paired total median, s |
| --- | ---: | ---: | ---: |
| Emperor native with replay | 2.093 | 0.484 | 2.14639 |
| Precompiled Rust table | 2.208 | 0.304 | 2.14617 |
| Precompiled C table | 2.161 | 0.276 | 2.14617 |
| Specialized Rust worker, warm incremental build | 3.778 | 1,504.816 | 3.73426 |
| Specialized C worker | 2.593 | 418.330 | 2.58215 |

The Emperor local path took less time than both rebuilds on all 50 answers. It lost to resident Rust 49 times and to resident C 50 times. All workers checked the finite requirement. Only the native worker also replayed each complete scan independently. Each new policy began a new stream in this trial. We tested actual midstream adoption separately.

The model adapter and service together had a median of 2.146 seconds. In a separate control with a scripted wrong answer and correction, paired local medians were 0.644 ms for Emperor, 0.481 for resident Rust, 0.429 for resident C, 3,053.6 for the Rust build and 853.8 for C. These controls do not count as live errors.

Setup matters. In the live run, fresh output-directory build and process launch took 4,635 + 114 ms for the Emperor worker, 914 + 150 ms for resident Rust, and 457 + 25 ms for resident C. These times and the first warmup are outside each edit. This is an amortized experiment with a previously designed host and oracle. It excludes toolchain installation, application design, human review and deriving the correct specification.

[Plan](Plan.md) · [Cases](cases.py) · [Live responses](results/live.jsonl) · [Paired trials](results/paired.jsonl)

## Asking the assistant to design the byte step

A second trial used twelve two-state tasks. Each needed a genuine change after an incumbent had consumed one byte. The host required all 512 transitions and a 4,100-byte suffix to agree. The assistant separately wrote a bounded register program or a pair of pure Boolean expressions in the C and Rust editors. Only closed, validated input forms could reach workers. The data paths interpreted the same accepted proposals as cells. Each task allowed one repair.

| Editor and live path | First attempt | Final success | All-case median, s | Success median, s | Total for 12 tasks, s |
| --- | ---: | ---: | ---: | ---: | ---: |
| Emperor registers, native update | 11/12 | 11/12 | 2.173 | 2.160 | 29.783 |
| C expressions, specialized rebuild | 12/12 | 12/12 | 2.414 | 2.414 | 29.637 |
| Rust expressions, incremental rebuild | 12/12 | 12/12 | 3.575 | 3.575 | 43.825 |

**Failure on parity.** At state zero and input zero the proposed Emperor program changed state when it should have stayed at zero. The correction omitted the mandatory event instruction. The first proposal failed its behavior check, the second its syntax check. Both consumed time. C delivered one more solution in slightly less total time. The editors differ in expressiveness, prompt length and familiarity. These results do not establish general language ability.

Replaying the eleven successful Emperor answers on four paths gave these medians. The host interval includes transport and the checked handoff. Local time includes the editor. Its variation is comparable to the differences between hosts.

| Same register answers | Host, ms | Whole local path, ms |
| --- | ---: | ---: |
| Native with history | 0.2429 | 0.9449 |
| Precompiled Rust with history | 0.1748 | 1.0768 |
| Precompiled Rust table | 0.1158 | 0.9495 |
| Precompiled C table | 0.1088 | 1.0226 |

The Rust history host was faster on 11/11 matched host intervals. Its sum including editor time was 11.681 ms against 11.538 ms for native. These single measurements give little reason to rank total local editor speed. Both history paths checked the prefix, projected the observed edges, and checked the suffix with Splendida. One used the checked native instruction model and executable pages. The other used a trusted dense Rust scanner. The ordinary data controls used a simpler prefix check.

[Plan](author/Plan.md) · [Tasks and prompts](author/tasks.py) · [144 hand-written feasibility checks](results/author-fixture.jsonl) · [Live responses](results/author-live.jsonl) · [144 paired replays](results/author-replay.jsonl)

## When is native code worth installing?

The [adjacent-pair study](PairPlan.md) recorded [1,192 exchanges](results/pairs.json). For 88 accepted same-policy replacements, the median internal worker time was 37.1 µs. For 88 refusals it was 6.2 µs. The corresponding round trips were 70.4 and 39.3 µs. One MiB query round trips took 12.952 ms with native replay, 1.771 ms with native report checks only, 0.693 ms in the Rust control and 0.566 ms in C. Report-only results cannot authorize a history change. The timings include pipes and different checking work.

The [owned exchange study](OverlapPlan.md) used the same publication and history machinery for both backends inside one process. These results cover proposal construction through the checked first suffix. They exclude remote assistance, initialization of the incumbent and shutdown.

| Suffix | Native median, uniform | Data median, uniform | Native median, bursty | Data median, bursty |
| --- | ---: | ---: | ---: | ---: |
| 64 B | 23.7 µs | 9.55 µs | 30.7 µs | 8.40 µs |
| 1 KiB | 39.05 µs | 24.60 µs | 47.40 µs | 23.80 µs |
| 64 KiB | 952.75 µs | 967.05 µs | 914.90 µs | 942.20 µs |
| 1 MiB | 14.66 ms | 15.15 ms | 14.61 ms | 15.16 ms |
| 16 MiB | 234.41 ms | 243.45 ms | 233.39 ms | 242.96 ms |

At 16 MiB, native won all 32 pairs. Median paired native/data ratios were 0.9618 and 0.9597. The [frozen criterion](OverlapPlan.md#suffix-size) required a margin beyond 5% in at least 14 of 16 pairs with both order groups agreeing. Data qualified through 1 KiB. Native never qualified. The direction shifted, but there was no qualifying crossover.

In the [overlap experiment](results/mix.csv), three readers each consumed a 64 KiB suffix on a different generation. All 128 batches per backend met the illustrative 16 ms screen. The largest observed batch was 1.159 ms for native and 1.556 ms for data. A fourth admission was refused under the three-version limit and succeeded after older readers released their versions. This tests pinned lifetimes under a controlled schedule. It cannot establish a production deadline, simultaneous cutover, peak resident memory or platform safety.

[Size pairs](results/sizes.csv) · [Overlap trace](results/mix.csv) · [Measurement code](overlap.rs) · [Screen calculation](overlap_report.py)

## Replay

From this directory with Python 3.10 or newer, run `python -IBO records.py`. The [offline checks](records.py) verify record structure, plan and prompt consistency, parsed proposals, oracle answers where recorded, pair summaries and schedule coverage. They recompute the descriptive results. They cannot authenticate wall clocks or recover omitted malformed text. They execute neither assistant responses nor native workers.

To rerun the paired workers on a supported trusted host, use new output paths. These are real builds and can take several minutes. The driver leaves its scratch build directory for inspection. The following assumes Clang can find the local C headers and linker. Use the final `--cc-flags` option for any local toolchain settings.

```sh
python -IB cycle.py --replay results/live.jsonl --out matrix-local.jsonl --cc clang
python -IB analyze.py results/live.jsonl matrix-local.jsonl
python -IB author/trial.py --out qualification.jsonl --cc clang
python -IB author/trial.py --replay results/author-live.jsonl --out author-local.jsonl --cc clang
python -IB author/report.py results/author-live.jsonl author-local.jsonl
```

[Pair instructions](PairPlan.md#reproduce) and [overlap instructions](OverlapPlan.md#replay) cover the local-only studies. An optional trusted Python adapter reads a UTF-8 prompt on stdin and returns JSON with `text` and optional numeric `tokens_in`, `tokens_out` and `provider_ms`. Only an explicit `--assistant` selects live, potentially billable requests. The [configuration and contributions](../../../../../ACKNOWLEDGEMENTS.md#live-replacement-experiments) are recorded separately. No credentials are required to inspect or replay the submitted data.

## Environment and source versions

Intel Core i5-10210U, Windows x86-64 build 26300, Python 3.14.7, Rust 1.100.1 GNU, Clang 22.1.4 with LLD, compiler-rt and MinGW headers. Rust used optimized builds with overflow checks and explicit [incremental compilation](https://doc.rust-lang.org/rustc/codegen-options/index.html#incremental) for specialized edits. C used C11 and `-O3`. No timing outliers were removed. These measurements are dependent on the host, workloads, compiler settings and service.

| Experiments | Emperor | Splendida |
| --- | --- | --- |
| Matrix and adjacent pairs | [02bb349](https://github.com/KirtusJ/Emperor/commit/02bb3493e8135bbe7bac626854a9eb257b3e748d) | [7fe3957](https://github.com/KirtusJ/Splendida/commit/7fe39577a497cc6441a1d81828f89d226ce80fd1) |
| Constrained authoring | [90712ed](https://github.com/KirtusJ/Emperor/commit/90712ed3a023402f52267aaf776ba064cde18abb) | [bebcf8b](https://github.com/KirtusJ/Splendida/commit/bebcf8bfeb044d113fe7bd2fd92fb334efa8acad) |
| Owned exchange | [a14ef33](https://github.com/KirtusJ/Emperor/commit/a14ef332a89491bd159df9306ffb22b861c57f42) | [4315a21](https://github.com/KirtusJ/Splendida/commit/4315a21b48f1e14547f472099ec14e725eb6f2c4) |

Use the indicated pairs to reconstruct the original executables. Rebuilding at a later commit tests the current software. The published records describe the listed versions.
