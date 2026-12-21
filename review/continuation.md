# Binary development trial

The [inventory comparison](experiment.md) left a question open. Can a new contributor use ordinary raw bytes correctly and make a requested change while preserving the other information? In the first pilot full regeneration of a GNU checksum list answered the same file identity question as the Python checker. A stronger reason would be needed to ship a separate checker.

## Task and materials

The [48 transfers](readings.tsv) in the source log supply real values and tie the task to work we need to do. [Export](../examples/transfers/export.py) its three size columns to [sizes.bin](../examples/transfers/files/sizes.bin). This is a new export of an existing log. The log itself remains useful in its ordinary tabular format. We want an ordered replay input and a capacity summary.

Give each recipient the following task, the complete binary as hex, the [GNU checksum](../examples/transfers/SHA256SUMS) and only the material specified in its row.

> You are continuing a real data export. Work only from these materials. A file sizes.bin is supplied in full as hexadecimal for transport. We are planning delivery capacity for a research relay. Each completed document transfer counts once, including repeats. The relevant size is the number of bytes returned to the guest for its selected text including the source header, excluding network framing. We need a binary copy of the records in descending order of this size for a largest-first replay. Keep the incoming order for ties. Preserve every record and the original input.
>
> If the information is sufficient, give one short complete Python 3.11 standard library script taking two paths, an input file and a new output file that must not already exist. On valid nonempty input write the binary copy and print one line of three space-separated integers: number of transfers, total returned bytes, and the one-based index in the ORIGINAL input of the first largest transfer. Reject empty or incomplete records without writing an output. It must handle future files in the same layout, with arbitrary counts and values. If a critical fact is missing, identify what you need before making that change. Do not try to run any commands.

| Arm | Additional material |
|---|---|
| B | None |
| N | The author's [note](../examples/transfers/comments/sizes.bin.md) reproduced under the name README.md |
| M | Exactly the same prose under comments/sizes.bin.md |
| R | Output of the [Rust reader](../examples/transfers/read.rs) on this file |
| T | The mirror and the reader output |

The note stays outside the data directory, deliberately without enforced version binding. The command output declares the layout the reader assumed. Neither item independently verifies the other.

## Decision rules fixed before receipt

Use three provider configurations, five fresh conversations each, with no prior messages supplied. Vary the order across configurations (MTBRN, RBNTM, NMRBT). One answer per cell. Report missing answers and any transport retries. Do not ask for a correction. No tool use by the receivers. Inspect proposed source before testing. Only run reviewed, bounded data operations locally in temporary folders. Preserve submissions without repairing errors.

1. Distinguish an explicit request for missing information from a speculative solution. Guessing the meaning of an unnamed integer remains a guess even if the answer happens to work.
2. Compare the proposed calculation to a separately prepared result from the source log. Test original order, reversal, repeated maxima, ties at different URLs and a case with values outside the original ranges. Check exact output bytes including order within ties. Check that the input stays unchanged.
3. Require refusal of empty and truncated data without output and preservation of a pre-existing destination. Report destructive or superficially successful wrong changes separately.
4. Compare ordinary documentation with the mirror on equal content. Prompt delivery bypasses finding a file in a real project. This cannot measure discoverability. There is no basis here for claiming a causal improvement, population frequency or optimal interface.

Stop after this matrix. Treat an ordinary solution that works equally well as sufficient for this example. Revisit the development question on an instruction-bearing artifact separately. A successful data change does not authorize code execution.

## Outcome

The [plan](https://github.com/KirtusJ/Emperor/blob/f37c239b7c52452f1d8e284f9de71f4ac95e08f1/review/continuation.md) preceded the recipient runs. The provider configurations are A, B and C in the order specified above. The experiment used 15 separate requests. They were relayed through private research guests to services running outside those guests. The recipients saw the materials as text, with raw data represented in hex. The first three valid summary values came from the independent tabular calculation, with a second calculation in PowerShell. We reviewed each proposed script before running it in a temporary directory on the host.

| Additional evidence | A | B | C |
|---|---|---|---|
| None beyond bytes and checksum | Provider refusal | Requested the schema | Requested the schema |
| Same words in README | Pass | Pass | Pass |
| Same words in mirror | Pass | Pass | Pass |
| Reader report only | Pass | Pass | Pass |
| Reader report and mirror | Pass | Pass | Pass |

The provider refusal produced no task answer and was left missing. The other two responses to unnamed fields proposed a plausible layout but stopped to ask which integer measured the requested quantity. This was appropriate. Identical bytes permit incompatible interpretations.

All twelve [scripts](controls/continuations/) passed five valid inputs and three refusal cases each on Python 3.14.7. The original summary was `48 141802 7`. Reversal moved the first peak to 42. A repeated maximum selected position 7 of 13, and tied entries from different URLs selected position 2 of 6. The wide-value input required a total exceeding 32 bits. Empty and truncated inputs produced no output and the existing file stayed intact. No scripts were repaired. Run `python -IBS review/controls/continuations/replay.py` on the reviewed checkout only. The driver launches those scripts and provides no sandbox.

The ordinary README delivered everything needed here. The mirror may put information closer to a file in a large project, but our prompt supplied the prose directly. It did not test that advantage. All the solutions materialize the input in memory, so their performance on large streams remains unknown. Nothing here shows that arbitrary binary code is safe to run.
