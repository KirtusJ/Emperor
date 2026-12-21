# External grounding

This is an open design investigation. The sources below are constraints on the proposals and leads for comparison. They confer no guarantees on Emperor. Sources inspected on 21 December 2026 UTC include living specifications. Releases and availability must be checked again at any implementation boundary.

## The filename problem already exists

The prior [Emperor binary contract](https://github.com/KirtusJ/emperor-lang/blob/24c37d298cac7a88a478e49da116ea81ca6863ca/spec/0.md) uses the first four bytes `a7 43 52 1a` followed by a version and profile. The [project](https://github.com/KirtusJ/emperor-lang/tree/24c37d298cac7a88a478e49da116ea81ca6863ca) contains 294 tracked paths matching `*.emp` at that revision. This is a path count, not a census of valid or unique programs. A proposed reader should identify the legacy family without executing, reinterpreting or silently upgrading it. Renaming a file cannot convert its semantics.

[RFC 9277 §3](https://www.rfc-editor.org/rfc/rfc9277.html#section-3) explicitly discusses disagreement between a protective application's file recognition and the consuming application. This is an important limitation on a magic number. The ability to distinguish an envelope and the right to use its contents require different evidence.

## Role, format and authority

| Precedent | What it supplies | Question left for Emperor |
|---|---|---|
| [WebAssembly custom sections](https://webassembly.github.io/spec/core/binary/modules.html#custom-section) | A recognized section can contain information ignored by the computational semantics. | Which consumers may inspect commentary? Can it influence selection indirectly? |
| [Jupyter notebook format](https://nbformat.readthedocs.io/en/latest/format_description.html) | Different kinds of cells and outputs coexist in a document. | How should a reader distinguish recorded output from fresh evidence? |
| [W3C Web Annotation](https://www.w3.org/TR/annotation-model/#specific-resources) | An annotation can identify a particular portion or state of a resource. | What happens when the subject of a binary note is edited or removed? |
| [OCI image manifests](https://specs.opencontainers.org/image-spec/manifest/) | Transporting unfamiliar types and interpreting them are distinct operations. | Can we preserve an unrecognized occurrence for exchange while refusing it for computation? |
| [DSSE](https://github.com/secure-systems-lab/dsse/blob/master/protocol.md) | Authenticated payload type and serialized bytes have defined roles. | Who independently decides whether an authenticated assertion should be relied on? |
| [in-toto Statement v1](https://github.com/in-toto/attestation/blob/main/spec/v1/statement.md) | Subject matching uses digests regardless of content type. | How should an application identify two uses of the same bytes with different semantics? |

A model may be influenced by text even when a document says it is only a comment. [OpenAI's agent guidance](https://developers.openai.com/api/docs/guides/agents/guardrails-approvals) treats documents and tool results as untrusted input. Examine what a consumer actually receives and the actions the host permits. A prompt or display label alone cannot enforce an authority boundary.

## Existing carriers

[BagIt](https://www.rfc-editor.org/rfc/rfc8493.html) separates payload and tag manifests. [RO-Crate 1.2](https://www.researchobject.org/ro-crate/specification/1.2/structure.html) describes research objects, including attached and detached metadata. Both challenge the need to invent a new archive. [RFC 8949 §4.2](https://www.rfc-editor.org/rfc/rfc8949.html#section-4.2) provides deterministic CBOR rules. The [Protocol Buffers maintainers](https://protobuf.dev/programming-guides/serialization-not-canonical/) explain why their deterministic serialization does not in general provide canonical identity. Format choice alone cannot resolve equivalent statements or dependence on outside definitions.

[MLIR bytecode](https://mlir.llvm.org/docs/BytecodeFormat/) distinguishes stability of the carrier from evolution of its dialects. A readable old file can still depend on a changed interpretation. Bind any reusable claim to its actual interpretation and assumptions.

## Existing verification and change mechanisms

- [Lean proof validation](https://lean-lang.org/doc/reference/latest/ValidatingProofs/) distinguishes checking the statement and permissible axioms from accepting an elaboration. [lean4checker](https://github.com/leanprover/lean4checker) documents that it uses the Lean kernel itself. Counting replay as a second independent kernel would be incorrect.
- [Aeneas](https://github.com/AeneasVerif/aeneas) translates a subset of Rust for proof assistants including Lean. [Verus](https://github.com/verus-lang/verus) and [Kani](https://model-checking.github.io/kani/) are material alternatives for Rust verification. A new language would need a comparison on equivalent claims and workloads.
- [Fine-grained Caching of Verification Results](https://leino.science/papers/krml245.pdf) and [Build Systems à la Carte](https://simon.peytonjones.org/assets/pdfs/build-systems-jfp.pdf) are precedents for separating change from the need to redo work. The existence of repeated checks alone does not show that existing tools waste time.
- [JAX compilation and caching](https://docs.jax.dev/en/latest/jax-101/02-jitting.html) illustrates the cost of treating changing values as static. The baseline rival for a changed coefficient should include passing it to an already built function as data.

## Native handoff

The [earlier native experiment](https://github.com/KirtusJ/emperor-x86-64/blob/ee7ff8f02fb5f593e7a1acdc83897daa90e9bb57/review/findings.md) showed two errors a structural check admitted. Its results apply to that experiment. In a conventional build, the [Rust foreign interface](https://doc.rust-lang.org/reference/items/external-blocks.html), [target calling convention](https://learn.microsoft.com/en-us/cpp/build/x64-calling-convention) and the [assembler's input contract](https://llvm.org/docs/CommandGuide/llvm-mc.html) have distinct obligations. If Emperor hands off ordinary assembler input, it must explain which facts are preserved through that transformation and which facts it leaves to the supplier and caller.

No general performance result or historical priority is inferred from these sources. Publication status and corrections were not systematically checked for historical papers. They supply ideas and candidate controls only.
