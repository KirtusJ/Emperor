# Locating events in a byte stream

[Reader and measurements](positions/README.md) · [Original criteria](https://github.com/KirtusJ/Emperor/blob/bd87272cffd888e618b1ea48bd891956194351bd/languages/x86-64/fold/packed/SELECT.md)

A receiver often needs the **byte offset** of a particular event. Examples include jumping to a source line, positioning a caret by replacement-decoded scalar number, and finding where a review rule became decidable. Define the operation relative to an existing cursor and a new immutable slice. Run no new user-supplied code.

## Contract

From a checked binding and valid current carry, return the zero-based offset of event k in the supplied slice, or absence. k starts at zero. Return the byte that emitted the event. In particular, for the deferred whitespace policy it is the confirmation byte, which need not be the start of the offending span. For the scalar counter it is a byte offset in the **raw input**, even when a replacement would change the encoded length. No grapheme or screen cell interpretation is available. The original cursor must remain usable and unchanged. Reject input length greater than 2³²−1 for a single query.

Let P(i) count events on the first i bytes relative to the current carry. A correct answer j is characterized by P(j) ≤ k < P(j+1). Absence means P(n) ≤ k. A non-strict comparison with k may point at an earlier event. Do not add 1 to an untrusted ordinal. A carry is a finite control state. Counters do not wrap.

## Plan and falsifiers

Probe a left block of floor(n/2) bytes. When its total is strictly greater than k, keep the incoming state and search that block. Otherwise advance by that block, taking its state and subtracting its total from k. At size one, test that byte. A query with k ≥ n can end immediately.

* The sum of lengths passed to the leaf should be at most n. Bytes may be reread. Recursing into a left block must **not** use its outgoing state. Skipping it must **not** reset the state.
* There should be at most 1+ceil(log₂ n) nonempty probes for n positive, with no heap allocation or external index. A bound in calls is different from a bound in data reads or cycles.
* Check the query against independent event offsets, every control state in a dedicated policy, both conventions and both formats. Include empty and missing events, plateaus, adversarial partitions, scores at their integer limits, wrong-policy attempts, and queries with a pending UTF-8 continuation.
* Prove the functional result and work bound for the logical loop. State how those proofs depend on the existing checked leaf and how the Rust code is tested independently.

[Rank/select](https://vigna.di.unimi.it/ftp/papers/Broadword.pdf) motivates the operation. The implicit event sequence here depends on the initial control state. A NUL-delimited path manifest supplies a case where treating the input as text would be incorrect. Use a corpus that includes arbitrary non-UTF-8 path bytes and newlines. [GNU find](https://man7.org/linux/man-pages/man1/find.1.html) documents the framing.

No preprocessing is assumed, so direct comparisons with indexed query latency would be misleading. Compare [Rust iterator positions](https://doc.rust-lang.org/std/iter/trait.Iterator.html#method.nth) and [char_indices](https://doc.rust-lang.org/std/primitive.str.html#method.char_indices) on valid UTF-8. A single linear traversal producing all positions may be preferable if many offsets are needed.
