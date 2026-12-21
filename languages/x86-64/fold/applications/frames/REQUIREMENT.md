# Counting non-runt framing candidates

Given arbitrary raw bytes from an offline file, ignore everything before the first flag (hex 7E). Each subsequent flag closes a span and opens the next. Within a span, a control escape (7D) introduces the next octet. An escaped 7D contributes one data octet. A pending escape at the closing flag aborts the span. Count a completed span once iff it was not aborted and contains at least four decoded octets. Unterminated final data never count. Preserve state across every split, including immediately after an escape.

This isolates the flag, transparency and short-frame rules of [RFC 1662 §§4.1–4.3](https://www.rfc-editor.org/rfc/rfc1662.html#section-4). Assume a zero receiving control character map, a 16-bit frame check sequence, and no octet-framing errors. No payload delivery, checksum test, validity judgment or live network access. Synthetic cases only. In hex:

| Input | Count |
|---|---:|
| `01 02 03 04 7E` | 0 |
| `7E 01 02 03 7D 7E` | 0 |
| `7E 01 02 03 7D 7D 7E` | 1 |
| `7E 01 02 03 04 7D 7E 00 00 00 00 7E` | 1 |

## Test before extending the implementation

1. Use unchanged Emperor [89f069e](https://github.com/KirtusJ/Emperor/tree/89f069e20bedc5e922f7e2bb0e1d221aab159ca1) and [Splendida 53f9a64](https://github.com/KirtusJ/Splendida/tree/53f9a640aa484ef161ac4a8f54418ee59be2bd36) for a direct ten-state policy, both ABIs and the existing literal proof path. Reject a wrong successor even if its immediate event is right. Check all state-byte pairs and a batch oracle which splits before unescaping.
2. Separately ask how many control states are necessary even with offset and count available. Test whether the eight-state packed path is in scope.
3. Measure additional work to support reusable composition. Left tracks pending escape. Its event reports whether the **current** byte occupies the escaped position. Right takes the raw byte plus that bit, tracks unsynchronized or decoded length 0 through 4 (saturating), and reports candidate completion. Require equivalence from all twelve input pairs, even pairs that will be merged. Distinguish the cost of the new proof interface from that of the application and the old proof rules.
4. Report elapsed windows separately. They do not measure human engineering hours. Grounding and problem selection preceded the implementation. This is a transfer exercise with a known construction idea, not a blind sample of programming work.
