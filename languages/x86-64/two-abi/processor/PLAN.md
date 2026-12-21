# Register and return observations

[Receiver's contract](../SPEC.md) · [Original controls](../controls.tsv) · [Earlier processor checks](../../processor.md)

Use only locally reviewed, statically linked arithmetic routines and a named test wrapper around each. No input path, received file or compiler output from the census can be called. Use one Windows x64 host. Exercise both argument-register projections from an assembly caller, including the Windows home area. This does not test a System V operating system.

## Observation

Measure all sixteen general registers, the call fall-through and four reserved eight-byte locations. Use distinct values in RCX and RDI in part of the grid. Check full RAX, the fourteen general registers other than RAX and RSP, RSP immediately after the return and a position marker derived from RIP at the continuation. The stack pointer at the call instruction must be 16-byte aligned. The caller saves its own registers independently of the member being tested. Never log process addresses. Arithmetic flags on exit, vector state and execution time are outside the claim.

Include a write within private scratch that should be visible and a pair of writes which restores that byte before return. The latter should be invisible. The observation cannot establish that there was no store during the call. Omit W17, whose stack adjustment is deliberately outside the wrapper's assumptions. That case remains an emulation test. Do not provoke a bad return address or test an untrusted callee. Failure to reach the observer is a failed run, never a clean observation.

## Predictions before measurement

Cross the following factors once for each fixed body. Compare against inclusive 10 unless explicitly stated otherwise. For a single argument register, four low words satisfy the predicate and nine fail it.

- Independently for EDI and ECX, use 0, 1, 9, 10, 11, 127, 128, 255, 256, 7FFFFFFFh, FFFFFF7Fh, FFFFFF80h and FFFFFFFFh.
- Independently select zero or a nonzero upper half for RDI and RCX.
- For RAX use 0, 1, 256, 2³² and the largest 64-bit word.
- Use two distinct register fills with nonzero RDX and RBX.

The product is 6,760 entries per body. Each particular low argument occurs 520 times. Count disagreements by observation, never by adding overlapping flags.

| Test | Predicted observations |
|---|---:|
| Nominal result for each shape on its correct argument, W09 and W10 included as additional valid alternatives | 0 failures |
| A nominal 10 predicate against the opposite register | 2 × 4 × 9 × 40 = 2,880 wrong results |
| W11 strict 10 in place of inclusive 10 | 520 wrong results |
| W12 signed comparison | 1,560 wrong results |
| W13 conditional low byte without clearing RAX | 4,056 wrong results |
| W14 uses the full RCX | 1,040 wrong results |
| W15 borrow mask without negation | 2,080 wrong results |
| W16 clears RDX | 6,760 changed register observations |
| W18 clears the high half of RDI | 3,380 changed register observations |
| A short strict operand 80h against intended strict 128 | 2,600 wrong results |
| Alter RBX while returning the right number | 6,760 changed register observations |
| Change one reserved scratch byte while returning the right number | 6,760 changed scratch observations |
| Change and restore the same byte | 0 final differences |

For the short operand the affected low words are 128, 255, 256, 7FFFFFFFh and FFFFFF7Fh. The true exclusive cutoff is FFFFFF80h. Also test the correct cutoff and the wide encoding of 128. Keep a wrong-convention constant-true check so that a structural refusal cannot be confused with a distinguishing return value.

These are exact predictions on fixed controls. Shared assembler, machine, hardware and caller assumptions preclude any population or independence inference.
