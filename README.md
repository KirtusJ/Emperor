# Emperor

Emperor investigates how people and AI systems can exchange binary work without losing the distinction between **data, commentary, claims and evidence**.

Suppose the same bytes occur twice in a project. In one place they supply a numerical input. In another they illustrate a mistake in a comment. A person inspecting the project needs to see the difference. A build tool needs to receive only the input. A proof about the first occurrence must not grant privileges to the second.

[Design questions](review/design.md) · [Prior work](review/grounding.md) · [Review method](review/README.md) · [Project record](review/baselines.md)

## Research scope

The proposed development protocol covers projects made of multiple `.emp` files. Rust applications, Lean proofs and native mathematical computation are the first intended uses. We are comparing a self-identifying file, a standard container and a manifest over existing files. A separate programming language would have to justify its cost.

The initial investigation is open. There is no released file specification or permission to run submitted code. Existing [Emperor Core images](https://github.com/KirtusJ/emperor-lang/tree/24c37d298cac7a88a478e49da116ea81ca6863ca/spec) share the proposed extension and belong to a different format.

## Attribution

Kirtus Justus. [MIT license](LICENSE). [AI acknowledgements](ACKNOWLEDGEMENTS.md).
