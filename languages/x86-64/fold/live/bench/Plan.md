# Timing plan for a bounded AI revision

The unit of work is an edit to the rules of a first-fault scanner. The assistant translates an English specification to sixteen next states, with an optional counterexample and one correction. Every method starts with an existing worker or source template. The receiver already has a separately written specification. No method has to design a compiler, discover the intended policy or author its own tests.

## Primary comparison

Run two balanced blocks of 25 live trials each. A block uses five different rules, five paths and five rounds. Each round has every rule and path once. Across a block every path receives every rule once and occurs in every position once. The second block reverses the order, rotates the paths and permutes the input and state encodings. [Cases and order](cases.py) fix the prompts, independent literal matrices, procedural oracles and scan suite. Freeze the plan before the live run.

The five paths are a resident Emperor host with full Splendida replay, resident parameterized Rust and C workers, a specialized Rust build with a warm incremental cache and a specialized Clang build. Engine, compiler, system and processor versions accompany the measurement. Start each model request with no conversation history. Hide the path from the assistant. Use the same service and settings throughout. Preserve timeouts, malformed replies and failed edits. Three consecutive adapter failures stop the series. Never execute assistant text, compiler options or paths. Only validated integer cells enter a fixed worker or an exact decimal literal substitution.

The primary interval starts before prompt assembly. It includes the adapter process, model service, transfer, parsing, local code generation or data admission, compilation and linking where needed, process entry if needed, worker checks, a first nonempty scan, six other external assertions, feedback and one repair if necessary. Closing a per-edit process counts. The common requirement and expected outputs are test fixtures prepared before timing. A live trial ends on acceptance or exhaustion. Report attempts, successes, failures, conditional and unconditional latency separately. Baseline resident builds, process launch, initial warm-up and creation of the first incremental cache are separate. They must be counted for a first-use comparison.

## Paired comparisons

Replay each recorded sequence of candidate values on each path once in rotating order. These are fresh local timings with no model call. Retain malformed or unavailable outcomes categorically. Report the effect of adding the same measured assistant time to each path as an estimate, separately from actual live times. Run a second control with one scripted wrong cell followed by a correction for each of the ten tasks on each path. This tests the repair cost even if no assistant ever makes a mistake. Do not mix this control into live success rates.

Every eligible edit has a whole-domain comparison of the one-byte behavior on five states and 256 inputs. A proposal must return the right next state and event. C and Rust are trusted implementations that may optimize this comparison. Emperor also checks the instruction envelope, encoded state map and mapped bytes. Only Emperor independently replays every measured scan before reporting it. Do not infer equal assurance. Different policies start separate logical streams. Actual same-policy code replacement, generation races and live carry across a changed representation have separate tests.

## Decisions and limits

Use medians, ranges, paired win counts and sums, with raw measurements. No outlier removal or significance threshold. The live sample includes network variation. The comparison concerns the bounded policy-edit pipeline with an existing independent oracle, including processing failures. It cannot decide open-ended application development, time to derive the oracle, general compiler speed, or relative safety. A win over recompiling a specialized worker is insufficient if a precompiled worker handles the same edit more cheaply.

The design uses balanced interleaving to address order effects discussed in the [Google Benchmark guide](https://github.com/google/benchmark/blob/main/docs/user_guide.md#random-interleaving). This is a fixed schedule. The Rust edit control explicitly enables [incremental compilation](https://doc.rust-lang.org/rustc/codegen-options/index.html#incremental). Both source paths use a local compiler and link a complete small worker. A library with an unchanged host would incur different costs.
