<picture>
  <source media="(prefers-color-scheme: dark)" srcset="design/dark.png">
  <source media="(prefers-color-scheme: light)" srcset="design/light.png">
  <img alt="Emperor" src="design/light.png" width="720">
</picture>

# A protocol for binary development

Emperor is a protocol for developing and reviewing binary programs, with machine-first languages for specific targets. The first language uses **raw x86-64 instruction bytes as source**. An application can supply the bytes directly, ask for a precise property and retain the exact buffer that passed. No text assembler or compiler runs on the program during that exchange.

[Protocol](protocol/README.md) · [x86-64 language](languages/x86-64/README.md) · [Typed loops](languages/x86-64/fold/README.md) · [Desktop integration](bindings/rust/README.md) · [Splendida proof assistant](https://github.com/KirtusJ/Splendida) · [Review record](review/README.md)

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
| Connect an editor to a proof assistant | [Rust caller with a binary request and reply](bindings/rust/README.md) |
| Separate a length proof from a safe copy | [Diagnostic record and measured costs](examples/record/README.md) |
| Investigate a complete bootable artifact | [512-byte interactive monitor for QEMU](os/README.md) |
| Check every path in a small abstract model | [Monitor invariant, proof and trace comparison](os/invariant/README.md) |
| Add a command to the monitor | [Two encodings and ten changed displacements](os/query/README.md) |
| Test how well a machine can explain a binary | [Thirty readings of one boot sector](os/query/reading/README.md) |
| Check an application claim beyond file identity | [Observation coverage and numerical bounds](examples/observations/README.md) |

## Scope of the alpha

The language covers one family of unsigned predicates. The protocol also supports ordinary binary data and a receiver's own exact references. Files may have optional external commentary. Comments never decide acceptance. The separate 16-bit boot experiment has its own receiver and does not extend the x86-64 language.

A successful comparison, a passing test, a theorem under a model, and permission to deploy answer different questions. The project provides no general x86 verification, sandbox, operating-system protection or assurance for safety-critical use.

[Baseline decisions](review/baselines.md) · [Research index](review/index.md) · [Emperor Lang artwork](design/README.md) · [AI acknowledgements](ACKNOWLEDGEMENTS.md)

Kirtus Justus · [MIT license](LICENSE)
