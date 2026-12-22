# Release check for count.exe

The inspected Windows x86-64 build of [count.rs](../count.rs) was 5,191,598 bytes.
Its SHA-256 was `fb5607cd8aef614f0d9ce8e042b4ca7280c5e24514a0f41952f14f247d166cdd`.

**This build rereads the source and proposed bytes after the proposal returns.**
A short proposal gets a second classification and a byte comparison. A 64-byte
proposal gets an identity comparison. A failed comparison takes the error path
before the member routine can process that chunk.

## Method

The inspection read the PE sections and COFF symbols with Python and decoded the file bytes
with the local LLVM 15 disassembler in x86-64 Intel syntax. All addresses below
are hexadecimal RVAs relative to the preferred image base `0x140000000`.
The text section begins at RVA `1000`, file offset `600`. It followed the
instructions from `count::main` at `1870`, including the relative branch
targets and RIP-relative constants. The inspection did not rebuild, modify or execute the image.

## What survived optimization

| RVA | Observation |
| --- | --- |
| `2014–202c` | The caller forms the output pointer in RSI, passes the source in RDX from R14 and the output in R8 from RSI, then calls `rechecked::propose` at `2730`. |
| `274c`, `2800` | The proposer can call the AVX2 byte comparisons at `26b0` or use scalar comparisons. It returns a length. The caller saves it in R11 and rejects values above 64 at `203c`. |
| `204a–206b` | Length 64 takes the `memcmp` call at `205b` with the two pointers and 64. A nonzero result goes to `257b`. The imported library supplies the actual comparison. |
| `2070–2081` | For a shorter length, four fresh `movdqu` loads from R14 at offsets 0, 16, 32 and 48 cover the whole source block. |
| `2087–2353` | The checker derives a new special-byte mask with packed SSE2 operations. It uses no mask returned by the proposer. |
| `2358–23cc` | It retains bit zero, each match and each successor. It counts those bits and rejects when the selection exceeds the proposed length. |
| `23d7–2415` | The loop selects the lowest remaining index. `23e9` reloads a selected source byte. `23ee` reads the corresponding candidate byte from RSI and XORs it. The loop accumulates differences and checks mask exhaustion, byte equality and exact length. The failure branches lead to `257b`. |
| `241b–2467` | Only an accepted block advances the output index. The loop handles further full blocks and copies the remaining 0–63 source bytes unchanged. |
| `2495–24ff` | After state decoding succeeds, the two ABI call sites are `24c7` for `member_system` and `24ff` for `member_windows`. |
| `257b–25b0` | Rejection constructs the error `reduction or result rejected`, sets the error flag and jumps to cleanup at `1962`. The error return goes through `1aca`. |

The caller passes the three markers `22 3a 5c` at `1c94`.
`Triplet::derive` repeats them across 64-bit words at `6f2b–6f5a`. The checker
uses those words, the low mask at `ba000` and the high mask at `ba010`.
For each XOR difference `x`, it forms `((x & low) + low) | x`. The compiler
combines the three results with AND, then uses `pandn` with the high mask.
Shifts, partial products using `pmuludq`, additions and shuffles gather the
flags in source order. The multiply constants come from `ba020` and `ba030`.
The proposal and checker share the marker values and selection rule. Their
classification instructions differ.

## Synthetic checks and limits

An in-memory Python unit harness interpreted all 156 straight-line instructions
from `2070` through `2353` on synthetic byte arrays. It used the image constants,
two independent 64-bit lanes for additions and shifts, and the decoded shuffle
indices. The SHA-256 of the half-open byte range `[2070,2358)` was
`84677964d3f1f3e9f2d750a0358b2ab63793983c7d5ffb604b2fa34a8820fbc8`.

* All 32,768 masks matched a byte-by-byte membership test. Each of 64 positions
  took every byte value against two backgrounds, all `78` and repeating
  `22 23 3a 3b 5c 5d a2 ff`.
* A separate Python model of the selection and comparison branches rejected
  all 192 introductions of a marker into the plain block and all 192 replacements
  of a marker with another marker, each against the old proposal.
* For each retained count from 1 through 64, a run of one fewer colons followed
  by ordinary bytes provided that selection. Across 4,224 length checks
  (0 through 65), only the exact projection and the 64-byte identity passed.
  Replacing one byte at each accepted output position rejected 2,016 short
  proposals and 4,096 full copies.

These are static observations and model checks for this image. The harness did
not execute the machine code or the imported `memcmp`. The test establishes
which bytes are compared under the ordinary immutable-input contract. Changing
an omitted ordinary byte to another ordinary byte can preserve the projection.
That happened at all 63 omitted positions in the plain block. The rejection
ordering applies to the current chunk. Earlier chunks may already have run.

## Replay the arithmetic

Run [the replay](replay.py) with Python 3.10 or newer and assertions enabled.
From this directory use `python3 -IBS replay.py`. The [trace](classification.txt)
contains the relevant constants and normalized LLVM 15 instructions in Intel
syntax. Each line starts with the hexadecimal RVA. The replay uses these data
directly, without an executable or a disassembler. It tests the recorded
arithmetic and the separate branch model. It does not authenticate the
disassembly or check a new executable. Repeat the inspection after changing
the compiler, flags, source or target.

[Measurement scope and reproduction](README.md)
