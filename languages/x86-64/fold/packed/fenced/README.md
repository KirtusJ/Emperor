# Fenced reader timings

[Current schedules](../README.md) · [Eight paths](basic.csv) · [Grouped comparison](four.csv) · [Input specification](../MEASUREMENT.md)

On one Core i5-10210U under Windows, processing four bytes per guarded group reduced time substantially relative to the guarded single-step P64F reader. The Rust control with an explicit count bound still won **all 80** whole-buffer pairs against the grouped reader. The original [timings](../RESULTS.md) describe different code.

| Paired whole-buffer comparison | Range of five median time ratios | Wins by numerator |
| --- | ---: | ---: |
| P32F / Rust 32 | 5.742–5.895 | 0/80 |
| P64F / Rust 64 | 8.448–9.176 | 0/80 |
| GB01F / P64F | 0.317–0.340 | 80/80 |
| GB01F / ER01 | 0.597–0.610 | 80/80 |
| GB01F / bounded Rust 64 | 3.879–4.347 | 0/80 |

Each ratio compares elapsed times from the **same run and round**, smaller favoring the numerator. The first two rows use the eight-path run. The other rows use its separate four-path counterpart. The bounded control uses the [count limit](../CONTROL.md) to replace an overflow branch. The integer semantics agree under the limit. The Rust controls do not offer a corresponding load-fence guarantee. These timings neither isolate the cost of a single fence nor measure resistance to transient execution.

## Conditions and replay

On 21 December 2026, Rust 1.100.1 x86-64 GNU, optimized with overflow checks, target CPU native. One process affinity mask (16), each run sequential, other work on the host. The eight-path run preceded the four-path run. Each used five fixed inputs and four call widths with 16 rotations, plus setup and bulk controls. The independent preflight ran before each timed run. No tuning or trimming against these data. Repeated measurements on one laptop provide no cross-machine or workload distribution guarantee.

From the parent directory follow the [input instructions](../RESULTS.md#repeat), adding `-C target-cpu=native` to the common Rust build before building **all** libraries. Use the ordinary runner first. Follow the [four-step commands](../grouped/README.md) for the bounded run with BMI2. To inspect the stored rows without native execution run

```sh
python3 -IBSO analyze.py --fenced fenced/basic.csv
python3 -IBSO grouped/results.py --fenced fenced/four.csv
python3 -IBSO audit_data.py
```

The readers require exact profile names and schedule order. A whole-file substitution from the unfenced run or a single old label fails. Passing this format check alone does not establish which instructions ran.
