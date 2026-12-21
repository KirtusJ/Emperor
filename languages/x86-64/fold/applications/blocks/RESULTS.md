# Cost and behavior of the four-state scan

The [predeclared reuse test](../../STUDY.md) succeeded for the [single selected application](REQUIREMENT.md). The first native construction was slower than the plain Rust loop in all 99 measured pairs. In this example the value of the profile is a small, checkable specification and precise rejection of the wrong behavior. It established no speed advantage.

## Structural comparison

* [Frozen Emperor](https://github.com/KirtusJ/Emperor/tree/ba2a2a0aec9e8f61896f7a3ffdc2902754bbfabb/languages/x86-64/fold) to [application](https://github.com/KirtusJ/Emperor/tree/d11184a40a3eaae6ead566dc9d3fdc35b43a681f/languages/x86-64/fold/applications/blocks) changes only the record of the freeze in STUDY.md and this application directory.
* [Frozen Splendida](https://github.com/KirtusJ/Splendida/tree/01aaf9d28d2a977274122fa7701cdd4b26b977e3) to [application](https://github.com/KirtusJ/Splendida/tree/9b90bb54d1baa71a27dc99ef0523390b3bc59e76) adds one [104-line Lean file](https://github.com/KirtusJ/Splendida/blob/9b90bb54d1baa71a27dc99ef0523390b3bc59e76/proof/lean/Splendida/Blocks.lean). The program, policy, proof, types, machine semantics, search, induction, limits and ABI rules use the frozen implementations.
* New inputs total 374 bytes. Two images use 148 and 153 bytes, one policy uses 53, and two certificates use 10 each. The executable body has 113 bytes of the available 114. Both algorithms in the comparison use the same abstract phases. The encoding and formula were devised for this application and count as work.
* Additional source in this directory comprises 78 lines of static bindings, 126 of Rust references and tests, 166 of Rust comparison code, 131 of Rust timing code and 161 of Python observation and reporting utilities. The measurements add 168 CSV lines including headers. The native tests rely on the calling conventions and a trusted build. They supply evidence and add no rule to either receiver. Only the optional application theorem depends on the additional Lean source. Its printed axiom list is `propext`, `Classical.choice` and `Quot.sound`.
* The implementation author had the published table and profile. An independent collaborator supplied both Rust algorithms without the native encoding. One uses a per-byte match, the other alternates searches for adjacent delimiters. These two references share an author. Another contributor supplied the progress lemma. They were assisted computations with a shared specification and host.

## Engineering record

These are wall-clock observations on 21 December 2026 UTC. They include simultaneous work and tool waiting. They do not measure individual effort.

| UTC | Observation |
| --- | --- |
| 13:10:00–13:44:26 | Initial machinery, first application, checks and study design, 34 min 26 s or 0.574 h |
| 13:44:43 | Sent the selection request |
| 13:46:35 | No task returned on the first delivery. Requested a shorter response on the same criteria |
| 13:46:59 | First and only task received |
| 13:47:59 | [Requirement](https://github.com/KirtusJ/Emperor/commit/5a222327978508d65d2f08126b498b3bdf628118) committed and read back |
| 13:51:32 | First encoded body in both wrappers passed both CLI type and certificate checks. Search recovered the expected four representatives |
| 13:52:25–13:52:48 | First application theorem compilation failed on an existential binder. Giving both binders explicit types fixed the syntax |
| 13:53:24 | Both image-specific Lean receipts checked |
| 13:54:40 | Linked leaf tests and both adverse controls passed |
| 13:56:14 | Original timings summarized |
| 14:00:57 | Rebuilt from clean tracked sources, including both kernel receipts |

The selection-to-first-acceptance interval was 6 min 49 s. The selection-to-reproduction interval was 16 min 14 s or 0.271 h. There were 14 recorded command batches for this application including platform inventory, disassembly, one syntax failure and a fresh rebuild. A batch can include multiple commands. This excludes repository management and editing. No previous candidate body was submitted to the checker. The first construction involved rejected paper designs, including a plan that separately cleared a bit at a projected cost of 117 bytes, too large for the short jump. Preserving that bit and recognizing two values of the star marker saved four bytes. No rejected calculation is counted as a successful machine run. No change to the frozen code was necessary. A single case, close to the size limit and chosen inside an expressly restricted domain, cannot estimate general engineering hours or justify a return on investment.

## What ran

The host was Windows 11 Pro x86-64 build 26300 on an Intel Core i5-10210U, 4 cores and 8 logical processors. Rust 1.100.1 GNU x86-64, LLVM 23.1.5, edition 2021, `-O -C overflow-checks=yes`, default CPU target. Cargo built the separate CLI tools with their release profiles. Python 3.14.7 ran the local process and file checks. Capstone 5.0.7 decoded the full 44 and 46 instructions in the two images. The [reproduction recipe](README.md) distinguishes tests of the formal model, offline Rust checks and the trusted statically linked functions.

Both calling conventions ran on the same Windows host. The public return values include the abstract final phase and the count. The 1,024 one-byte cells per convention agreed with the search-based reference, direct reference, explicit table and modeled step. All 1,062,880 pairs of a start state with a string of length 0 to 11 over slash, star and x agreed for each fixed leaf. Sixteen named examples per seed were also split at every boundary, including empty endpoints. The two reference algorithms separately agreed on the short strings. These tests do not exhaust arbitrary bytes at arbitrary lengths.

Changing a threshold at Windows offset 81 or System V offset 86 left a valid type derivation. State 2 on star changed successor byte 5 to 4 and emitted zero in both cases. Splendida detected the discrepancy. The wrong Windows and System V images were modeled only. A dead high-byte control failed both structural checks.

## Execution time

[Paired blocks](paired.csv) contain total nanoseconds, measured with `Instant`. The table gives median ns per call followed by the median and observed range of **paired ratios of elapsed time**, native binding divided by Rust. Lower is better. Native includes state encoding and decoding. Rust includes seed and length guards, checked accumulation and final packing. Both calls are out of line. [The driver](measure.rs) checked both against delimiter search, used an optimization barrier on inputs and outputs, warmed each with one full block and alternated order over 11 measured rounds, native first in round 1. Each block reread 2 MiB in total, with 65,536, 512 or 2 calls on an unchanged buffer. No process startup or verification is timed inside these calls.

Sparse places one complete span at the start of every 1,024 bytes and fills the rest with x. Dense repeats `/**/`. Mixed selects from slash, star, x and y using the upper two bits of a specified 32-bit linear congruential generator with a reset seed for each size. Counts and states are for a single buffer starting outside. No corpus sampling or independent-machine replication is implied.

| Pattern | Bytes | Count | Phase | Native ns | Rust ns | Ratio | Range |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| sparse | 32 | 1 | 0 | 442.6 | 143.8 | 3.071 | 2.991–3.448 |
| dense | 32 | 8 | 0 | 446.6 | 86.4 | 5.162 | 3.074–5.464 |
| mixed | 32 | 0 | 2 | 443.9 | 95.0 | 4.750 | 2.844–4.871 |
| sparse | 4096 | 4 | 0 | 56597.1 | 16782.0 | 3.379 | 2.098–3.408 |
| dense | 4096 | 1024 | 0 | 56462.7 | 9847.9 | 5.732 | 4.924–5.859 |
| mixed | 4096 | 121 | 0 | 56560.7 | 25770.3 | 2.187 | 2.084–2.264 |
| sparse | 1048576 | 1024 | 0 | 14468650.0 | 4258650.0 | 3.395 | 3.098–3.428 |
| dense | 1048576 | 262144 | 0 | 14529300.0 | 2520850.0 | 5.716 | 5.482–5.866 |
| mixed | 1048576 | 32767 | 0 | 14459400.0 | 13850250.0 | 1.049 | 1.023–1.162 |

## Verification cost

The [in-process timings](receiver.csv) use preexisting, immutable Windows buffers. Each operation has one warm-up block and eleven timed blocks, reversing mode order between rounds. Each type block has 8,192 calls, each check block 512 and each search block 256. These include construction and disposal of each result. The [fresh-process timings](process.csv) use the Python process clock around process creation, pipes, the CLI, local I/O, exit and collection of output. They use one warm-up and eleven measured invocations per mode. They exclude loading the launcher, checking its returned result and compilation. The three modes perform different amounts of file and pipe I/O.

| Operation | Median in process | Median fresh process |
| --- | ---: | ---: |
| Emperor type check | 1.196 μs | 42.122 ms |
| Splendida check supplied map | 16.929 μs | 41.275 ms |
| Splendida search and recheck | 37.688 μs | 40.523 ms |

The optional Lean 4.19.0 kernel path built and checked a declaration for the exact inputs. The first two whole commands, including Lake startup and imports, took 47.873 s for Windows and 49.420 s for System V. With clean build outputs, the corresponding invocations took 47.603 s and 45.871 s. All four receipts were byte-for-byte equal to the requested snapshots with their respective headers. This is a separate route from the standalone checker. It verifies within the formal model and does not refine the Rust executable.

The current process, machine, power management, scheduler and concurrent activity were uncontrolled. An optimization barrier is a compiler hint. The medians and ranges describe variation within these runs. They cannot establish a general processor cost, predict the economics of a future instruction family or rank Emperor against Rust as languages. [The measurement plan](../../MEASUREMENT.md) records the prior comparison and its scope.
