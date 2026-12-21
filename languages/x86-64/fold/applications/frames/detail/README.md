# Live frame diagnostics

[Build the reader](../README.md#try-the-reader) · [Transfer rule](https://github.com/KirtusJ/Splendida/blob/e782c89492735922128bf41ee9c77c48a781b680/docs/handoff.md) · [Measurements](MEASUREMENTS.md) · [Instruction schedules](SCHEDULES.md)

Use this option when a count-only stream is already in progress and detailed diagnostics become useful. The [driver](../migration.rs) first reads a specified number of raw bytes with the compact scanner. It then attempts to restore the detailed scanner using the retained abstract state. It never rereads a byte from the start of the file.

## Example

From the frame directory, after the [build](../README.md#try-the-reader), run

```sh
printf '~}x12}'   | "$out/count" --detail-at 6
printf '~1234}'   | "$out/count" --detail-at 6
printf '~}x12}x~' | "$out/count" --detail-at 6
```

The first two produce the same JSON line. One prefix has three decoded bytes and the other has four. Both end mid-escape. The ten-state scanner has discarded this distinction.

```json
{"status":"pending","bytes":6,"count":0,"candidates":[10,11]}
```

In the third case the next byte resolves the ambiguity at offset seven. Both possible spans now have at least four decoded bytes. The last flag closes the span and opens a new one. The reader processes that flag exactly once.

```json
{"status":"ready","bytes":8,"count":1,"exact_at":7,"escape_bit":false,"length_capped":0}
```

The offset is an unsigned decimal count of consumed bytes. Zero and the end of the file are allowed. A value past the end, a failed binding or a disagreement causes failure. Require a successful exit and a complete reply. A pending reply is a valid result. Both replies report the total count through the end of the supplied bytes. The count refers only to [candidate spans](../REQUIREMENT.md).

## Representation and limits

The [escape table](../escape.ft01) supplies a bit to a six-state length tracker, which uses the [clear](../clear.ft01) or [raised](../raised.ft01) transition. The [detailed policy](spans.ft01) numbers its abstract states as six times the escape bit plus the length code. Code zero means no opening flag and appears as `null` in the length output. Codes 1–5 represent lengths zero to four, capped at four. These IDs differ from the native register values.

| Source class | Possible detailed IDs | Consequence |
|---|---|---|
| Unsynchronized | 0, 6 | A run of escapes can preserve ambiguity indefinitely. |
| Pending with at least three data bytes | 10, 11 | Any next byte resolves the current state. |
| Other eight classes | One each | Open the new reader immediately. |

This rule uses the entire [source class](../spans.fc01), including any possibilities ruled out by the observed prefix length. Even an empty input switched at zero leaves candidates 0 and 6 under this rule. The caller could retain more history or simply start in detail mode when it knows in advance that it needs these diagnostics. The first exact position is relative to the information used. The old length need never become identifiable.

Both images, the [identity map](spans.fc01), and the compact map to the same latent product are checked before transfer. [Tests](../switch_tests.rs) alternate Windows to System V and System V to Windows across cuts of all words through length nine over the three input classes. Of 280,483 cuts, 191,316 allowed an immediate switch, 86,200 required more bytes and 2,967 were still ambiguous at the end. A separate algorithm tracks both latent possibilities and checks the unconsumed tail. Equal event histories alone cannot authorize opening the detailed reader.

## Evidence

The [process replay](../replay.py) checks the images, including the experimental schedules. The optional Lean run asks for literal cascade claims on the regular detailed images and the independent schedule for each ABI. For a single kernel theorem about the transition between two programs, use [the joint replay](https://github.com/KirtusJ/Splendida/blob/e782c89492735922128bf41ee9c77c48a781b680/docs/handoff.md#optional-kernel-replay) with the regular images. The CLI keeps the regular 104-byte detailed loop. The performance controls are separate.
