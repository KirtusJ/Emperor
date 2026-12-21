# Admission to a diagnostic record

This is a constructed receiver policy, fixed before the implementation. Use a conventional checked copy as the baseline. An independently supplied function is relevant only when the receiver also has a reason to inspect that artifact.

## Intent

The receiver owns one 4,096-byte record. The header occupies offsets 0 through 31. The receiver must preserve these bytes. Starting at offset 32, it may store one supplied sequence, in order, leaving all subsequent bytes untouched. The source is a completed sequence with a separate declaration of length. Empty is permitted. Incomplete, inconsistent or oversized input must leave the whole destination unchanged. Byte counts refer to payload alone.

It follows that at most 4,064 bytes fit. This number comes from the receiver. It must not be inferred from the proposal. The SP01 profile can express the predicate on an unsigned 32-bit value. It has no information about a slice, a declaration's truth, the header, subsequent writes, consent or provenance. Width conversion, actual availability, destination extent and declaration consistency are independent obligations. A length that cannot be represented must not wrap.

## Comparisons before execution

1. Compare the ordinary receiver's operation with an oracle mapping bytes to the individual available slots, including both success and exact post-state. Include empty, full, and overlength payloads. Check every destination byte on rejection.
2. Against 4,064 compare independently supplied predicates for ≤ 4,064, < 4,065, ≤ 4,063, < 4,064, ≤ 4,065, ≤ 4,096, ≤ 32, ≤ 1,016 and ≤ 4,294,967,295. The first two satisfy the policy. Verify disagreements at an actual input. A recognized mismatch differs from unsupported syntax or missing evidence.
3. For numeric checks include 0, 1, 31, 32, 33, 4,062 through 4,065, 4,095 through 4,097, 65,535, 65,536, 7FFFFFFFh, 80000000h and FFFFFFFFh. Use numbers for very large sizes. Do not simulate possession of a large buffer.
4. Challenge caller evidence independently. The following are required rejections even though the number presented passes a correct predicate.

| Actual situation | Presented number | Mistake |
|---|---:|---|
| 4,065 bytes | 4,064 | Last zero-based index |
| 4,096 bytes | 4,064 | Header subtracted twice |
| 4,096 bytes | 1,024 | Count of four-byte words |
| 65,536 bytes | 0 | Narrowed through 16 bits |
| 12 available | 4,064 | Short source |
| 4,065 available | 4,064 | Extra data |
| Header changes to 64 bytes | 4,064 | Obsolete policy |
| 4,000 usable destination bytes | 4,064 | Wrong capacity |

A conventional receiver that has the source and destination can do this work without SP01. Record the extra assurances and costs separately. Test the evidence about a proposal as data. Never treat the proposal as permission to copy or as code to run.
