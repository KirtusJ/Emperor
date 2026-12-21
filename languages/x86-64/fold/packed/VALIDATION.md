# Validation of the fixed four-argument functions

## Scope of the evidence

The [question](STUDY.md) concerns verification reuse across applications and the cost of one additional permitted read. This page separates language acceptance, policy agreement, the mathematical result, the linked image and measured processor behavior.

| Claim | Evidence and boundary |
|---|---|
| Exact code and table shape | [Rust controls](../tests/packed.rs) replace each code byte with every alternative, 65,280 refusals. All reserved bits in every P64 position are exercised. P32 has no reserved bits. |
| Meaning of the table | [Splendida release tests](https://github.com/KirtusJ/Splendida/blob/fdeefa9812a6b6262f88d3b6ce31890731db91e5/tests/packed.rs) change every bit in the two mail tables individually, 24,576 refusals. Changing the first event of a live row can pass the shape check but must fail the selected policy. |
| Modeled traversal | [Kernel theorem](https://github.com/KirtusJ/Splendida/blob/fdeefa9812a6b6262f88d3b6ce31890731db91e5/proof/lean/Splendida/PackedProof.lean) over the exact code, policy and data. All 12 combinations of three policies, two layouts and two calling conventions produced the expected receipts. Four changed images and four changed tables produced no receipts. |
| Native behavior | [Linked tests](tests.rs) compare the actual symbol addresses and bytes, then cover all 18,432 live single-byte transitions. Additional tests feed the table itself as input, change argument conventions or layouts 24,576 times and attempt an incompatible switch at each point. |
| Access order and ABI | [Capstone and Unicorn](processor.py) decode the four reviewed bodies. Each ran in 12,624 emulations including arbitrary transitions, cross-register noise, empty input, overlapping immutable regions and reads at both ends of pages above 4 GiB. The instrumentation compares the full ordered list of reads and writes, including the return address, and checks preserved registers and the result. |
| Process boundary | [End-to-end comparison](bridge.py) compares 168 stream results, with marker sequences at different offsets across a 32 KiB read boundary. It also requires refusal on malformed lengths, changes of meaning and policy swaps. |

One counterexample is useful for consumers. The canonical FT01 bytes `46 54 30 31 00 ff 00 00` describe one state. Changing the last-state byte to 1 and adding another `ff 00 00` row gives a different policy with different legal seeds. Both produce identical all-zero native data and use the same executable. The binding keeps the original policy as well as the data.

The tests ran under Windows x86-64, Rust 1.100.1, Lean 4.19.0, Capstone 5.0.7 and Unicorn 2.1.4. Emulation is an additional observation and does not establish instruction refinement. The theorem uses the abstract register behavior including the masked count, status-bit extraction, fixed countdown and exact two reads per iteration. Linking, memory attributes, machine instruction semantics and the Rust implementation remain trusted or independently tested. No arbitrary submitted instructions are called.

## Extension cost

The first packed path required new implementation and proof work. The [protocol](STUDY.md) was posted before implementation. It retained the existing FT01 parser, byte stream semantics, cursor bounds, countdown and result packing approach. The register-only instruction checker and state-map synthesis were not sufficient for the extra data argument. The new path uses canonical index states, which also removes any search over possible encodings.

| New layer | Physical source lines in named files, including blanks and comments |
|---|---:|
| Emperor type rule and CLI | 177 + 53 |
| Splendida Rust rule, generation and CLI | 242 + 86 |
| Lean layout, step, traversal, literal replay | 136 + 125 + 91 + 75 |
| Fixed symbol declarations, binding and reader | 120 + 148 + 81 |

These counts exclude metadata, imports in existing modules, tests, documentation, measurements and policy files. They describe the initial implementation. Session time on 21 December 2026, measured from the first literal code and recorded to one second, was 2 min 10 s to the first complete two-tool check of the 12 existing cases, 6 min 58 s to all 12 literal proofs and 10 min 28 s to the tested stream process. Background tasks ran in parallel. Earlier design, later review, hardware provisioning and publication are outside these intervals. No human-hour estimate follows. The first proof drafts had missing reduction and arithmetic steps, repaired before acceptance.

## Replay

Run the [build instructions](README.md) in this directory first, then use the same shell variables and functions.

```sh
cargo test --offline --locked --manifest-path ../Cargo.toml
program --test binding.rs -o "$out/tests"
"$out/tests"
python3 -IBSO bridge.py "$type" "$tool" "$out/reader"
python3 -BO processor.py
```

Only the last command requires the emulator packages. See the [literal replay procedure](https://github.com/KirtusJ/Splendida/blob/fdeefa9812a6b6262f88d3b6ce31890731db91e5/docs/packed.md) for an independent route. That procedure requires trusted Lean dependencies, checks the complete receipts and uses no network during proof checking after toolchain setup.
