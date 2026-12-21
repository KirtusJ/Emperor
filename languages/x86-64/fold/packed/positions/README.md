# Locating a byte in a stream

[Program and proof reuse criteria](../SELECT.md) · [Cursor method](../binding.rs) · [Streaming query](../query.rs) · [Standalone replay and Lean theorems](https://github.com/KirtusJ/Splendida/blob/53f9a640aa484ef161ac4a8f54418ee59be2bd36/docs/events.md) · [Process tests](files.py)

A query finds the byte responsible for one event in the receiver's policy. The ordinal and offset start at zero. The program still reports the count and carry at EOF. Use the ordinary counter if only the total matters.

## Example with a Git path list

From the [parent directory](../README.md#try-a-count), follow the build instructions through the reader, using Splendida `7ade03fe6372` or a compatible checkout. This POSIX example uses the System V artifact. Choose the Windows artifact for a check on Windows and preserve all bytes when piping.

```sh
t=positions/terminators.ft01
"$tool" derive p32 < "$t" > "$out/nul"
"$tool" check p32 sysv "$t" p32-sysv.bin < "$out/nul"
printf 'a\000b\000' | "$out/reader" p32 "$t" "$out/nul" verify-select 1
git ls-tree --full-tree -rz --name-only HEAD > "$out/paths"
"$out/reader" p32 "$t" "$out/nul" select 1 < "$out/paths"
python3 -IBSO positions/files.py "$tool" "$out/reader" "$out/paths"
```

Expect `4  2  0  3` separated by tabs for the first input. Those numbers are input length, event count, final control state and position. A dash in the last column means absence. Only trust the report on exit 0. Exit 1 indicates a runtime or replay refusal, 2 a rejected binding and 3 a command or I/O failure. Use canonical unsigned decimal ordinals up to 2⁶⁴−1 without a sign or leading zeros. Omitting the operation **and** ordinal retains the three-field output.

[Git's -z mode](https://git-scm.com/docs/git-ls-tree#Documentation/git-ls-tree.txt--z) makes the NUL byte a reliable path terminator. A newline and invalid UTF-8 can occur inside the name. The [11-byte policy](terminators.ft01) recognizes terminators, including those following empty names. It does not validate paths, guarantee a final delimiter or authorize file access.

## Operation

* `Cursor::select(bytes, k)` searches one immutable slice of at most 2³²−1 bytes with the current state. Its ordinal and offset refer to the slice alone. The cursor is unchanged.
* `Binding::query(k)` starts at state zero and uses ordinal k within the **whole stream**. `push` returns all four cumulative fields. Each chunk is counted once. The one chunk containing the event is searched using its *incoming* carry. A failed update preserves the previous fields. Switching layouts or calling conventions requires identical policy bytes.
* `verify-select` adds Splendida's independent sequential replay for each chunk. It uses the receiver policy directly. The two implementations share the policy, the actual bytes, the chunk boundaries and the process. Passing both cannot establish that input is complete, that a policy is appropriate or that the native instructions are correctly modeled.

For local length n and n > 0 the selection search passes a total length at most n to at most 1 + ceil(log₂ n) nonempty probes. It can read the same prefix several times. With the reader's 32 KiB buffer the **additional** lookup effort is at most 32 KiB and 16 probes across the stream. Verification adds one independent pass. Large numbers of queries may justify a persistent index. There is no throughput claim for selection.

## Interpreting positions

| Policy | Example | Location |
|---|---|---|
| [Block delimiters](../../applications/blocks/README.md) | `/* */` | Closing slash at 4 |
| [Mail candidates](../../applications/mbox/README.md) | `From X` | Space at 4 |
| [Replacement-decoded scalars](../../applications/utf8/README.md) | C2 followed by 41 | Two positions, 0 and 1. C2 is counted immediately, even before its validity can be decided. |
| [Whitespace flags](../whitespace/README.md) | Space, tab, 40,000 spaces, exclamation mark, LF | Indentation flag at 40,002, where the nonblank confirms it |

If C2 ends a chunk, querying the following 41 in isolation with the pending state returns local offset zero. The stream's second event is at one. A UTF-8 error reporter would need its own position contract. The scalar policy has no error event. Neither scalar offsets nor whitespace confirmation bytes locate an editor highlight by themselves.

## Evidence

The [tests](../tests/positions.rs) covered every initial state of a dedicated eight-state policy, both ABIs and both layouts. They checked 718,272 combinations against direct position arithmetic and instrumented lengths, including 340,928 hits. A separate 34,596 chunk comparisons covered six policies, all three-part splits of the short examples, implementation changes and independent replay. The test harness forces a near-overflow prefix internally. Safe callers cannot install that state. A probe failure propagates as an error.

[Process tests](files.py) on the two real manifests and synthetic examples produced 188 matching queries and 24 refusals. The path lists were captured from the repository roots with `git ls-tree -rz --name-only COMMIT`. The middle ordinal is floor(count/2). No path strings have to be decoded.

| Tree | Bytes | Entries | First / middle / last positions | SHA-256 of path stream |
|---|---:|---:|---|---|
| [Emperor](https://github.com/KirtusJ/Emperor/tree/cd582af156bfd5700186d0cb8fec8036dbadbd29) | 11,947 | 324 | 14 / 6,970 / 11,946 | `4ea07aeac15af0d831f9b83fd0fdfacb5d72040de6329d1fa6fd57368090cc49` |
| [Splendida](https://github.com/KirtusJ/Splendida/tree/6441bcfa420d5efbfc71664ca4caaa559f46da3e) | 4,395 | 172 | 14 / 2,232 / 4,394 | `2873a7faa8d0334f48707d73669fa5d0396a971fd0c542a7f8df56a245e5d083` |

On 21 December 2026, work on the generic position proof began at 16:50:01 UTC. The first checked reader run against the two manifests finished at 16:56:05. The original packed kernel driver accepted all four literal images with the NUL policy and rejected both Windows row tables with the first event cleared by 16:56:30. Time here measures an automated session with concurrent tasks, excluding earlier design and subsequent documentation. It cannot estimate person-hours.

**What was reused.** All four instruction streams, instruction type rules, packed data format and SK01 kernel driver stayed fixed. The new work includes a selection algorithm, its proof, a streaming client, a separate observation checker and tests. It moved a query into a client with a reusable proof. It does not prove the full Rust implementation, OS or hardware correct.
