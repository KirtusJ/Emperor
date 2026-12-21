# One edit to a monitor

This is a bounded experiment on the [published monitor](../README.md). The old sector keeps its original identity. The question is whether a control-flow and data-access check contributes anything beyond ordinary tests when a change moves code. A second question concerns the effort needed to encode one design with and without an assembler. Neither route has authority to run a proposal.

## Freeze before encoding

One author will supply a symbolic insert and then a hand encoding. A separate assembler operator receives the same symbolic program and the same 183 baseline bytes. Both must preserve the existing encodings outside the insert apart from required relative displacements. Hold the assembler output and fault sites back from the author until first submission. Record the first comparison and allow at most one disclosed correction. This isolates encoding and layout on a shared design. It cannot measure the quality of independently designed programs.

Use one contiguous insertion at an instruction boundary. Include any intended label retargeting in the listing. Leave the first ten bytes alone. No more than 200 code bytes in all, zero fill through offset 509 and the original 55 AA signature. A complete assembly must have no outstanding relocation. Keep key and teletype services, page and stack assumptions from [the existing model](../invariant/README.md). Require at most 16 active bytes of monitor stack including the interrupt frame. Firmware itself may go deeper. If this takes more than two new instruction encodings in the model, or a change of abstract domain, stop and report the cost.

## Behavior

Keep every old behavior except on byte 3Fh. After echoing that question mark, output the current index I and rolling value V as two uppercase hexadecimal digits each, then one space. Neither register nor any byte of the page may change at the next key boundary. As before, the initial state is I = V = 0, all page bytes zero, with a single greater-than prompt. Only uppercase hexadecimal keys affect V. A colon sets I to V, a period writes V at I, a slash reports the value there and both period and slash advance I modulo 256. An equals sign reports the sum. Ignore non-printables except CR, which generates CR and LF.

Freeze these tests with a fresh state per row. The notation is Python bytes. After each key compare the incremental output including trailing spaces, the page, and the requested I,V state where instrumented. Record what the observable-only check would miss. Use both entry aliases and include initialization from nonzero memory. The full 256-way sweep covers every raw key from one nontrivial prefix. Do not interpret the set as a probability sample.

```python
[
    b"?", b"???", b"0123456789ABCDEF?", b"A5:3C???", b"aAbBcCdDeEfFgG?",
    b"9:;@AFGZ[az~?", b"\x00\x08\x09\x0a\x0d\x1b\x1f\x20\x7e\x7f\x80\xff?",
    b":/?/=??", b"12:AB.?=?12:/?", b"FE:12.34.56.?=FE:/?/?/?=",
    b"FF:7.?/??=", b"01:FF.00:01.=?00:/?/?=", b"A5:3C.?=?\r?",
    b"00:FF" + b"."*256 + b"?=00.?=", b"80:01.02.03.80:/?/?/?=",
    b"F:0:1:2:3:4:5:6:7:8:9:A:B:C:D:E:F:?",
    b"?0?F?A?:?.?/?=?\r?", b"A5:3C" + b"?"*256 + b".?=",
    *(b"A5:3C" + bytes([k]) + b"?" for k in range(256)),
    b"12:34.", b"12:34?."
]
```

Remove all question marks and also compare those streams against the old behavior. The last pair exposes a hidden change to I or V after correct printing, since the one subsequent write must place 34h at 12h. Record a divergence before a query as such. A separate check on the 256 writes must reach I = 00, V = FF and total FF00, then I = 01, V = 00 and total FE01 after the overwrite. The wraparound case starting FE must produce the following exact bytes.

```python
b">FE:12.34.56.?0156 =009C FE:/12 ?FFFE /34 ?00FE /56 ?01FE =009C "
```

## What counts as a stale field

Keep one candidate per inherited direct jump, conditional jump or near call with the same logical source and destination, same opcode and field width, and a changed displacement. Restore exactly that field's old bytes in an otherwise correct successor. Account for all baseline fields including those excluded by this rule. Do not select faults from the gate outcomes. A separate geometric count over all hypothetical insertion points is background only. It includes points that would violate the startup constraint. It does not select the design or replace the population for the actual change.

Only a reviewed fixed image can proceed to a firmware test. The stale-field comparison is confined to bounded analysis and instruction simulation with modeled interrupts. No submitted file becomes host code. Check the clean cases before fault cases. Keep the behavioral oracle independent of the structural decoder and comparison with the expected file. Count timeouts, unsupported actions and tool failures explicitly. Record every combination of result from the behavioral tests and the closure check. A possible path in a conservative model need not be an actual execution. A structural rejection alone is evidence about the model.

If ordinary testing catches all eligible changes, stop this direction. If it misses any, distinguish an observational escape from a true additional protection by giving a concrete witness or stating the missing implication. A byte comparison with an independently known correct file always detects these changes. The case of interest is when no such file has been independently established. No broader grammar follows from this experiment.
