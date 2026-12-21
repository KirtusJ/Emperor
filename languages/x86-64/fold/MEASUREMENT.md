# Timings for the streaming task

Read [the study criteria](STUDY.md) first. The task will be selected after fixing the receiver versions. A program that cannot be expressed in the profile does not qualify for a performance comparison. No program chosen by the selector or read from a path will run as native code. For a successful application, the only native entry is a fixed, locally reviewed, statically linked leaf. Otherwise report the missing measurements.

## Record the cost of adoption

Record the beginning of development and a conservative elapsed interval through the last infrastructure decision. The next interval begins with a single task request. Record at least the receipt of the first response, a committed requirement, the first working program, the paired check and the end of reproduction. Keep the original goal even after failures. Report observed elapsed time, machine dependencies and the work of writing the reference, images and contract. Identify changes by path against the two frozen revisions. Log any new theorem or extra trusted assumption. Do not turn assisted elapsed time into a measure of human labor.

## Fixed comparison

* Use one ordinary Rust implementation of the specified rule in the same executable, input and output widths as the static native call. Prevent inlining at the comparison boundary. Use Rust 2021 with `-O`, checked overflow, no target CPU tuning and the available Windows x86-64 toolchain. An idiomatic optimization or alternative algorithm may be included as a separately named comparison.
* Keep steady invocation, in-process verification of immutable buffers, proof search including recheck, and fresh-process CLI work separate. Record the treatment of process I/O, any warm-up, what is inside each timed loop, the host and version. Test-only preparation, compiler and build costs are distinct. An opaque compiler barrier is a hint and cannot establish that work was done. Check outputs before timing.
* Use a 32-byte, 4,096-byte and 1,048,576-byte buffer when applicable. Include at least a sparse-event workload, a dense-event workload and fixed-seed mixed bytes or symbols. Describe the generator and actual event counts. Include count and final state in equivalence checks. State any deviation and why.
* Warm up the compared paths. Use 11 paired rounds in alternating order, with repeated calls per timed block and identical inputs for each pair. Record all rounds. Report median ns per call and the range of paired timing ratios. For CLI startup, record at least five separate process invocations. For optional kernel replay, give individual whole-process observations and limits. Do not use a minimum as a claim of expected speed.
* Interpret each result only for these builds and host conditions. Rounds on one machine are dependent. No general speed ordering, security comparison or causal explanation follows. If the verifying path costs more or the native program is slower, keep the result.

[Kalibera and Jones](https://doi.org/10.1145/2464157.2464160) distinguish multiple levels of timing variability. The scope here is deliberately limited to within-machine observations. See also [Rust's optimization barrier](https://doc.rust-lang.org/stable/std/hint/fn.black_box.html).
