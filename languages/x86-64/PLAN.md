# Unsigned threshold functions as binary assembly

The source of a function in this experiment is its complete x86-64 instruction stream. A caller supplies an independent inclusive upper bound for an unsigned 32-bit reading. The function must return zero or one in EAX for every possible input in EDI under the System V AMD64 convention. This does not change the existing Windows profiles.

## Competing approaches

1. When a receiver has already approved one exact string or a small finite set, compare entire strings. The [Emperor trial](https://github.com/KirtusJ/Emperor/blob/12405a8f988b9751a0058c779132417003777edc/review/instructions.md) fixed two references before the proposals.
2. Use conventional assembly and its labels. They address the real inconvenience of recalculating branch displacements during editing.
3. Try a small language of complete native encodings with a receiver-supplied mathematical intent. Test whether an alternative outside the first two byte strings can be admitted for all inputs without accepting their invalid mixtures. Reject an extension that merely gives another spelling of a fixed list.

## Challenges

- Unsigned < 11 and unsigned ≤ 10 agree on every input. Changing just one of the two choices can silently change the answer.
- A 64-bit compare reads bits outside the argument. A signed compare can pass every small example. A short immediate is sign-extended. An inclusive limit of 4,294,967,295 requires a cutoff outside the 32-bit range.
- A reviewer suggested nine bytes might already be the minimum. Try comparing against 11, subtracting a register from itself with borrow and negating the result. Check that the old value cancels for every input. Reject any inference of speed from length alone.
- Cross-check the instructions against ordinary assembly and the intended condition with independent arithmetic. Compare against compiler output. Do not run received code or claim a general decoder, formal processor model, sandbox or replacement for assembly tools.

The protocol, this language experiment and the 16-bit boot monitor have different purposes. No translation through this experiment is required to use either of the other two.
