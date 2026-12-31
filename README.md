<picture>
  <source media="(prefers-color-scheme: dark)" srcset="design/dark.png">
  <source media="(prefers-color-scheme: light)" srcset="design/light.png">
  <img alt="Emperor" src="design/light.png" width="720">
</picture>

# A protocol for binary development

Emperor is a protocol for developing and reviewing binary programs, with machine-first languages for specific targets. The x86-64 profiles check restricted machine instructions. For variable-body programs the **instruction bytes are the source**. In the [table profiles](languages/x86-64/fold/packed/README.md), an FT01 policy supplies the behavior. The fixed code and derived data have to pass independent checks. An application can supply the bytes directly, ask for a precise property and retain the exact buffer that passed. No text assembler or compiler runs on the program during that exchange.

[Protocol](protocol/README.md) · [x86-64 language](languages/x86-64/README.md) · [Typed loops](languages/x86-64/fold/README.md) · [Unicode example](languages/x86-64/fold/applications/utf8/README.md) · [Functions with a contract](languages/contracts/README.md) · [Desktop integration](bindings/rust/README.md) · [Splendida checker and proofs](https://github.com/KirtusJ/Splendida) · [Review record](review/README.md)

## A well-typed program can be wrong

A reader is meant to count carriage-return and line-feed pairs. On `0D 0D 0A` it should report one. [Both versions pass the type check](languages/x86-64/fold/README.md#why-a-type-check-is-useful-and-insufficient). One clears the state on the second carriage return and reports zero. Checking the state transition exposes the error before either program needs to run.

## A first program

[Download the eight-byte source](languages/x86-64/borrow.bin). It returns 1 for an unsigned 32-bit reading no greater than 10 and 0 otherwise. The target uses the System V AMD64 integer convention. The program is a function body. Do not launch it as an executable.

To check the source from a local checkout, build the reference recognizer once with Rust. In a shell with binary input redirection, run these commands from the repository root.

```sh
rustc --edition 2021 -O languages/x86-64/check.rs -o check
./check 10 < languages/x86-64/borrow.bin
```

A successful check exits silently with status 0. Repeat with 11. That claim fails because input 11 returns 0. [Splendida](https://github.com/KirtusJ/Splendida) can return that precise counterexample through its binary interface. Its standalone route does not require Lean.

## Choose the evidence you need

| Task | Worked example |
|---|---|
| Hand off a directory to another contributor | [Full inventory and optional file notes](examples/transfers/README.md) |
| Change six bits and preserve every other bit | [Partial consumers and a preservation proof](review/pilot.md) |
| Decide which exact code changes to authorize | [Three proposals against two preselected references](native/README.md) |
| Check behavior across multiple instruction sequences | [Language grammar, limitations and comparison](languages/x86-64/README.md) |
| Choose an argument register and check a compiler's output | [Unsigned predicates, compiler coverage and least witnesses](languages/x86-64/two-abi/census/README.md) |
| Distinguish return values from other processor effects | [Register, scratch and continuation measurements](languages/x86-64/two-abi/processor/README.md) |
| Turn a policy into checked machine code | [ER01 synthesis](languages/x86-64/fold/synthesis/README.md) · [First-fault construction](languages/x86-64/fold/synthesis/Columns.md) · [Comparison with Rust and C](languages/x86-64/fold/synthesis/Measurements.md) |
| Combine many state updates per event | [Checked routing, common operations and when caching loses](languages/x86-64/fold/circuit/README.md) |
| Check a complete byte traversal before use | [Static types and checked loop edges](languages/x86-64/fold/SPEC.md) |
| Return matching byte offsets to a caller | [Checked writes, short buffers and parallel indexing](languages/x86-64/fold/scatter/README.md) · [Worker costs](languages/x86-64/fold/scatter/Threads.md) |
| Compare two checkers with an actual processor | [The unsigned equality control](languages/x86-64/fold/TESTING.md#testing-unsigned-equality-against-the-processor) |
| Compare a rechecked stream against Rust, C and C++ | [Counter, stress suite and paired results](languages/x86-64/fold/applications/members/race/README.md) |
| Test when whole runs of input can be shortened | [64-byte reduction experiment](languages/x86-64/fold/applications/members/Blocks.md) |
| Use an immutable lookup table with a fixed native loop | [Packed layout, proof and desktop reader](languages/x86-64/fold/packed/README.md) |
| Find a record by ordinal in a Git path list | [Typed query and separate result verifier](languages/x86-64/fold/packed/positions/README.md) |
| Compare verification costs for new readers | [What transfers, measured intervals and limits](languages/x86-64/fold/COST.md) |
| Count member occurrences in previously validated JSON | [Command, indexed replay and literal application proof](languages/x86-64/fold/applications/members/README.md) |
| Check a counter that needs more than eight states | [Escape handling and the ten-state lower bound](languages/x86-64/fold/applications/frames/README.md) |
| Track partial input across read boundaries | [Four-state application, verification costs and timings](languages/x86-64/fold/applications/blocks/RESULTS.md) |
| Connect an editor to a proof assistant | [Rust caller with in-process verification and an immutable snapshot](bindings/rust/README.md) |
| Separate a length proof from a safe copy | [Diagnostic record and measured costs](examples/record/README.md) |
| Decide what a program of any shape can touch | [EH02, programs in cells](languages/x86-64/cells/README.md). [Humboldt](https://github.com/KirtusJ/Humboldt) runs on it |
| Hold a function of any shape to its contract | [CN01, functions with a contract](languages/contracts/README.md). [Canary](https://github.com/KirtusJ/Canary) 0.1 rests on it |
| Investigate a complete bootable artifact | [512-byte interactive monitor for QEMU](os/README.md) |
| Check every path in a small abstract model | [Monitor invariant, proof and trace comparison](os/invariant/README.md) |
| Add a command to the monitor | [Two encodings and ten changed displacements](os/query/README.md) |
| Test how well a machine can explain a binary | [Thirty readings of one boot sector](os/query/reading/README.md) |
| Check an application claim beyond file identity | [Observation coverage and numerical bounds](examples/observations/README.md) |

## Scope of the alpha

This is alpha 1. The current version is on `main`. Other branches hold earlier work that `main` already contains, or experiments that are not part of it.

The x86-64 language currently has two narrow families that say something about a result. [Unsigned comparisons](languages/x86-64/two-abi/README.md) have fixed register and result types. [Byte traversals](languages/x86-64/fold/README.md) support typed reads and a separate [bounded writer](languages/x86-64/fold/scatter/Layout.md) with disjoint storage and a capacity check. A register can be unavailable, a byte or a bit. A count can increase by one bit per iteration. The checker rejects uninitialized scratch reads and unbounded increments. The optional [packed layouts](languages/x86-64/fold/packed/README.md) restrict state to three bits and permit one additional read from a separate table per input byte. A well-typed function can still count the wrong thing.

Two wider profiles ask a different question, whether machine code stays inside its limits, and say nothing about results. [EH02](languages/x86-64/cells/README.md) is for whole programs on x86-64. [CN01](languages/contracts/README.md) is for functions on x86-64 and ARM64.

The protocol also supports ordinary binary data and a receiver's own exact references. Files may have optional external commentary. Comments never decide acceptance. The separate 16-bit boot experiment has its own receiver and does not extend the x86-64 language.

A successful comparison, a passing test, a theorem under a model, and permission to deploy answer different questions. The project provides no general x86 verification, sandbox, operating-system protection or assurance for safety-critical use.

Two optional [Lean jobs](.github/workflows/lean.yml) check the [application inventory](tests/lean.py) with warnings as errors and replay six writer examples in an [independent instruction model](languages/x86-64/fold/scatter/oracle/README.md). These use different pinned toolchains. The application job also [checks transitive axiom dependencies](tests/Axioms.lean) of eligible declarations in its inventory. The independent x86 job has a separate scope. See the [coverage and remaining assumptions](review/verification.md) before relying on any result.

[Baseline decisions](review/baselines.md) · [Research index](review/index.md) · [Emperor Lang artwork](design/README.md) · [AI acknowledgements](ACKNOWLEDGEMENTS.md)

Kirtus Justus · [The Emperor family](https://github.com/KirtusJ/Emperor-Family) · [MIT license](LICENSE)
