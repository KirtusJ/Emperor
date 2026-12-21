# Costs at the record boundary

This is a supplementary engineering question. The [correctness plan](PLAN.md) stands independently. No timing result can qualify a program as safe.

## Before measuring

A recipient may have to audit an independently supplied comparison, such as the leaf named in a submitted implementation report. Without that requirement the recipient should use the ordinary checked copy. This experiment does not dispatch or JIT-compile any proposal. It compares the work of three **different** service obligations. For all three, include layout, availability and declared-length checks, followed by copy or rejection.

* Plain. The recipient performs its own checks.
* Once. The recipient also inspects the artifact at registration. Measure registration separately. Charge subsequent records the comparison between their layout and the registered one.
* Repeated. Require the same inspection on each record. Include it inside the timed loop. This is an adverse cadence.

Compute elapsed time of complete batches, dividing by the number of records presented. Use the same input and output storage regimes, success checks and compiler options for all three. Measure zero, 32 and 4,064 payload bytes, 4,065 bytes at the true length, and 12 bytes declared as 4,064. Keep both rejection modes. The first one violates a capacity constraint and the second one challenges framing.

Use two working sets. Reuse one slot, then cycle through 4,096 slots of 4 KiB each in each of two disjoint buffers. A stride of 1,291 slots visits every slot in the larger set once per cycle. This is a capacity comparison. It neither forces nor counts cache misses. Avoid attributing a cold cache to an operation that touches almost no data on rejection.

Use one untimed warm-up batch per arm followed by twelve recorded batches per arm in balanced orders, covering all six orders twice. Retain all recorded times. Report the median and extent of the batch averages in nanoseconds. Show short and rejected inputs even if their times are dominated by loop overhead. Do not estimate individual-call tail latencies, rank close results, or extrapolate to other processors. This study does not address process startup, disk or network operations.

Use [Instant](https://doc.rust-lang.org/std/time/struct.Instant.html) and pass changing inputs, result and destination through [black_box](https://doc.rust-lang.org/std/hint/fn.black_box.html). This is a best effort to retain work. Check optimized output for the presence of the calls or equivalent operations. If timing or a compiler transformation obscures which work occurred, leave the attribution open. Check static size and the effect of a header change separately.

A positive result would require additional information about an actual independent artifact that the ordinary copy cannot provide. Comparing a contrived leaf with the body's own declared intent is insufficient. Do not use this comparison to recommend shipping a predicate to control ordinary copies.
