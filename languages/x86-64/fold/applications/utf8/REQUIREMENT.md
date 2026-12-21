# Counting scalars in a replacement decode

For any finite input, report the length of the scalar sequence returned by [UTF-8 decode without BOM](https://encoding.spec.whatwg.org/#utf-8-decode-without-bom). Use replacement errors and retain an initial U+FEFF. Every byte string is a legal input to the counter. A literal U+FFFD and a replacement each contribute one. Counts are neither graphemes nor UTF-16 units. This application must not authorize a string as well-formed.

Require the correct total after **every prefix considered as a complete stream**, even if more bytes later arrive. Do not buffer text, re-read an input byte, preprocess into classes in the caller, or require a special final call. A transfer across a read boundary must keep the exact continuation. For example, E2 82 has count one, E2 82 AC also has count one, and E2 82 41 has count two. An isolated 80 and an isolated C2 each count once. The pair C2 80 counts once. E0 80 80 and ED A0 80 each count three.

## Basis and alternatives

1. The [WHATWG decoder](https://encoding.spec.whatwg.org/#utf-8-decoder) supplies the boundary checks and error reprocessing rule. [Unicode 17, chapter 3](https://www.unicode.org/versions/Unicode17.0.0/core-spec/chapter-3/) describes substitution of maximal subparts. [RFC 3629 section 4](https://www.rfc-editor.org/rfc/rfc3629.html#section-4) defines legal sequences. The syntax alone does not choose the error policy.
2. [Höhrmann's decoder](https://bjoern.hoehrmann.de/utf-8/decoder/dfa/) is precedent for byte classes and finite-state decoding. The [bstr iterator](https://docs.rs/bstr/latest/bstr/trait.ByteSlice.html#method.chars) is a useful model for the caller's scalar-level view. [simdutf](https://github.com/simdutf/simdutf) explicitly leaves the result of `count_utf8` on malformed input implementation-defined. Compare it only on matching contracts.
3. Count the **first** byte of each unit. A valid continuation extends an already counted unit. At the first byte breaking a pending sequence, that pending maximal subpart already contributes one, and decoding restarts on the breaking byte. Counting output only when it becomes available could require two events on that byte. Starting early does not permit emitting an actual scalar prematurely.

## Design test

This is a harder application than the [block counter](../blocks/README.md). A collaborator proposed the workload independently of that counter. The register factorization was suggested after the workload was known. This is an extension study. A further proposal stays unread until the interface is fixed.

- First try the existing EF01 byte profile. Include the tempting valid-input shortcut. A failed candidate is evidence about that construction alone.
- If extending, preserve ordinary integer x86-64 without data-dependent memory accesses other than the in-order input or data-dependent branches. Compare packed register constants to the obvious indexed table. Expose any new trust obligations. Keep EF01 acceptance unchanged and require positive selection of the new profile.
- Preserve the receiver's independent table, explicit ABI, state representation and exact byte obligations. No executing received programs. Distinguish a type decision, state refinement and correspondence to hardware. A formal proof of any one is not a proof of the others.
- Compare every successor and event for eight abstract states and every byte. Exercise valid scalars, illegal lead and boundary bytes, truncated tails, different chunk partitions, a wrong well-typed classifier, structural changes and the maximum lengths analytically. Cross-check ordinary decoder behavior independently.
- Use reviewed, statically bound functions only for native experiments. Include real multilingual data and late-failing prefixes. Compare identical semantics separately from validation-only rivals, timing initialization, model checking and actual traversal separately where meaningful. Publish slower results.
- Account for new verifier source, proof changes, retained machinery and elapsed construction windows. A concurrent session does not yield person-hours. Do not count duplicate examples as independent applications.

The original short-body limit and linear event rule remain explicit in the [EF01 definition](../../SPEC.md). Changing the decoder policy would change the problem.
