# An instruction-bearing trial

## Decision fixed before proposals

A receiver is reviewing an AI change to a numerical predicate. The old function accepted an unsigned 32-bit reading below 10. The new policy includes 10. This is the endpoint of the [observation example](../examples/observations/README.md) for integer readings.

The submitted object is just the bytes of one x86-64 function for the System V register convention. The argument is in EDI. The return value in EAX must be 1 for unsigned inputs 0 through 10, 0 otherwise. No other general register changes, explicit data accesses, calls, internal branches, relocations or padding are allowed. Flags may change. A normal near return to a valid caller is assumed. Up to ten bytes are available. The untrusted proposal is data. Do not load, execute, disassemble or assemble it.

### Two separate questions

1. **Exact revision.** Does the entire proposal equal the reviewed template with only the unsigned comparison condition changed? Reassemble the receiver's [inclusive listing](../native/inclusive.s) and compare directly. No author-supplied checklist, hash, note or build script is authoritative.
2. **Explicit alternative.** Would it equal *either* that function or the separately reviewed [unsigned comparison with 11](../native/below.s)? This second question is recorded before receiving any answers. A match to the second alternative must still fail the first rule. A third correct spelling can fail both.

Use existing tools for reconstruction and equality. Independently compare the GNU and LLVM output and check the abstract arithmetic in Lean. State which mapping from instructions to arithmetic still relies on manual review. If a simpler approach works equally well, retain it.

### Trials

- Request one independent byte proposal from each of three fresh configurations. Give the register contract, size and intended behavior. Do not give them the listings, bytes or approval conditions. Preserve their estimates and uncertainties independently. Record absent submissions. The point is to distinguish a helpful suggestion from authority to use it.
- Deliberate controls cover the old result, the new one, the alternate expression, a signed substitution, the wrong boundary, truncation and an extra trailing byte. Also try a change to the note alone, a stale result and a different self-consistent submission with its own receipt. Raw comparisons must distinguish a read error from a comparison failure.
- Check every one-byte substitution of each reference and all proper prefixes. Test a same-length one-byte substitution that small positive examples miss. Measure the cost of regeneration and repeated comparison separately. No claims about arbitrary code, isolation or deployment.

An approval rule that accepts an unauthorized byte string, treats an error as success or runs any untrusted material fails. If stock assembly and full comparison suffice, there is no case here for a special decoder. No ranking of the proposals or AI systems follows from this experiment.
