# A correct return value can conceal other effects

[Predictions](PLAN.md) · [Assembly](fixed.s) · [Observation](observation.rs) · [Linked bytes](layout.py) · [Measured rows](measured.tsv) · [Write trace](writes.py)

A zeroing of EBX returned the correct answer on all 6,760 inputs. So did an unintended write to a private home slot. Comparing only the number would miss both. The final register and scratch checks detected both on **every input**. A third routine changed the same byte and restored it. It passed the final snapshot. A separate emulator trace recorded both writes.

## Measurement

The [precommitted grid](https://github.com/KirtusJ/Emperor/blob/d37656bdba0811873b1a81751a4e98bdcf7dd5eb/languages/x86-64/two-abi/processor/PLAN.md) gave 189,280 calls in 28 rows. There were 27 distinct, statically linked test bodies. X05 was called twice per entry under different intended limits. The table below reports counts per **row**. W01 through W16 and W18 come from the [earlier controls](../controls.tsv). W17 stays in emulation.

| Bodies | Condition | Wrong numerical results | Changed other registers | Changed scratch |
|---|---|---:|---:|---:|
| W01–W08, X01–X04 | All six nominal forms under both register conventions | 0 | 0 | 0 |
| W09–W10 | Correct alternatives outside the language | 0 | 0 | 0 |
| W11 | Strict at the inclusive limit | 520 | 0 | 0 |
| W12 | Signed comparison | 1,560 | 0 | 0 |
| W13 | No accumulator clear | 4,056 | 0 | 0 |
| W14 | Full argument width | 1,040 | 0 | 0 |
| W15 | Borrow without negation | 2,080 | 0 | 0 |
| W16 | Clears RDX | 0 | 6,760 | 0 |
| W18 | Clears upper RDI | 0 | 3,380 | 0 |
| X05 | Short 80h interpreted as strict 128 | 2,600 | 0 | 0 |
| X05 | Short 80h with its true cutoff | 0 | 0 | 0 |
| X06–X07 | Wide 128 and constant true | 0 | 0 | 0 |
| X08 | Clears EBX | 0 | 6,760 | 0 |
| X09 | Changes one home byte | 0 | 0 | 6,760 |
| X10 | Changes and restores that byte | 0 | 0 | 0 |

The register indices 1 and 6 in the data refer to RCX and RDI. Scoring the nominal limit-10 members against the opposite argument gave 2,880 discrepancies per row. It gave none on X07, which always returns true. This is why a wrong-register refusal alone does not guarantee an arithmetic witness. All predictions matched. The unoptimized caller build reproduced the table, with the same assembly and processor.

## What the harness observes

The Windows x64 caller saves its nonvolatile registers, reserves aligned private scratch and uses a direct call. The checked local build had all 27 expected bodies and corresponding direct-call targets in executable, non-writable code sections. At the fall-through the wrapper saves RAX, then reads RIP via a zero-displacement LEA. It compares this with the address of the next label computed before the call. The two instructions cover twelve bytes. The wrapper tests the continuation position and restored caller RSP, with zero observed mismatches. This is evidence of reaching that point, not a trace of every control transfer. A damaged stack can invalidate the observer itself.

RAX is checked at full width. The other fourteen non-stack registers are compared individually with their entry values. Only the four reserved eight-byte home slots are sampled for data changes. At input 10, Unicorn saw no ordinary store for X02, one write of 43h at entry RSP+8 for X09 and writes of 43h then A5h at that byte for X10. These are emulated observations distinct from the physical processor run. There is no claim that a final snapshot or a finite input set establishes general memory preservation.

The calculation uses [Windows x64 calling conventions](https://learn.microsoft.com/en-us/cpp/build/x64-calling-convention), [frame and unwind rules](https://learn.microsoft.com/en-us/cpp/build/prolog-and-epilog) and [Rust global assembly](https://doc.rust-lang.org/reference/inline-assembly.html). The normal path of the private wrapper returns according to the host ABI. The leaf bodies include deliberate departures from the receiver's contract inside that wrapper. There is no claim about exceptions, unwinding through a faulty leaf or running untrusted routines. RDI arguments here test the System V register projection on a Windows machine.

## Repeat on Windows x64

Review the fixed assembly and caller first. Use the GNU-hosted Rust target with symbols retained. The optional emulator requires Unicorn. The linked layout check reads the generated local test executable as data before running it. No checker or assistant depends on this test. The reported environment used an Intel Core i5-10210U, rustc 1.100.1, Python 3.14.7 and Unicorn 2.1.4.

```powershell
$dir = New-Item -ItemType Directory -Path (Join-Path ([IO.Path]::GetTempPath()) ([guid]::NewGuid().ToString()))
$exe = Join-Path $dir.FullName 'observation.exe'
rustc --edition 2021 -D warnings -O -C overflow-checks=yes -C strip=none observation.rs -o $exe
if ($LASTEXITCODE) { throw 'build failed' }
python -IBSO layout.py $exe
if ($LASTEXITCODE) { throw 'layout mismatch' }
$rows = & $exe
if ($LASTEXITCODE) { throw 'observation failed' }
if (($rows -join [char]10) -cne ((Get-Content -LiteralPath measured.tsv) -join [char]10)) { throw 'different measurements' }
python -BO writes.py
if ($LASTEXITCODE) { throw 'store trace mismatch' }
```
