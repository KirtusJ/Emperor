# Checking a change to a native predicate

The old function accepted unsigned readings below 10. Include the endpoint. The complete input is one raw System V AMD64 function of at most ten bytes. The receiver fixed [the contract and both assembly listings](https://github.com/KirtusJ/Emperor/tree/12405a8f988b9751a0058c779132417003777edc) before requesting proposals. None of the proposals supplied an executable, build command or definition of correctness.

## Outcome

| Proposed bytes in hex | Size | Exact revision | Either approved spelling |
|---|---:|---|---|
| [A](proposals/A.bin) · 31 C0 83 FF 0B 0F 92 C0 C3 | 9 | Different | [Below 11](below.s) |
| [B](proposals/B.bin) · 31 C0 83 FF 0A 0F 96 C0 C3 | 9 | Match | [At most 10](inclusive.s) |
| [C](proposals/C.bin) · 31 C0 83 FF 0A 0F 96 C0 C3 | 9 | Match | [At most 10](inclusive.s) |

All three gave the correct length. A explicitly reported encoding from memory without execution. B also predicted an effect on partial-register stalls. We did not measure that claim. C supplied an explanation of unsigned comparison. Each used the requested argument and result registers. None volunteered a different interpretation of the endpoint. These three answers do not estimate a general success rate.

The only changed bytes between A and B are the immediate and the condition. Allowing either immediate independently of the condition would admit two more functions. One rejects 10 and one accepts 11. Even the signed version using 9E instead of 96 passes small nonnegative examples. It accepts 0xFFFFFFFF as −1.

## Repeat without executing a proposal

Use a stable trusted checkout in an x86-64 Linux environment with GNU binutils, GNU cmp and Python 3.11 or newer. From this directory, create the receiver's expected bytes in a fresh temporary directory.

```sh
work=$(mktemp -d) || exit 2
as --64 inclusive.s -o "$work/inclusive.o" &&
objcopy -j .text -O binary "$work/inclusive.o" "$work/inclusive.bin" &&
cmp -- "$work/inclusive.bin" proposals/B.bin
```

This example assumes the trusted listing has no unresolved references, padding or external dependencies in the selected section. It compares the full raw section. It gives no approval to an object file, loader, caller, or another section.

For both policies, run `python3 -IBSO replay.py --all-cmp`. [replay.py](replay.py) only handles these fixed fixtures. The full [GNU run](https://github.com/KirtusJ/Emperor/actions/runs/50751858582) compared every single-byte substitution (4,590), proper prefix (18) and one-byte extension (512) of the two references with both expected strings. The counts include repeated inputs. It also distinguishes a missing reference from a mismatch, including a missing second reference **after** a match. A changed note, stale file, self-reported digest and duplicate match are separate controls.

A second build on Windows used Clang 15.0.1, rust-objcopy from LLVM 23.1.5 and GNU cmp. Run `python -IBSO replay.py --llvm` with the tools on PATH. This does ordinary byte comparisons for the edit sweep and uses external cmp for the other controls. Timings include process launch, disk access and test checks. On that host after one warmup, the min / median / max over nine trials in milliseconds were 211.119 / 216.572 / 235.342 for generating and checking both references and 109.197 / 114.280 / 122.396 for two external comparisons. Reusing a reviewed reference avoids reassembly. Even comparing nine bytes costs time across processes. These measurements say nothing about native function speed.

## Evidence boundary

The manual mapping follows [Intel's instruction reference](https://www.intel.com/content/www/us/en/developer/articles/technical/intel-sdm.html). XOR clears EAX before CMP. CMP sets carry on unsigned borrow and sets zero on equality. SETB tests carry and SETBE tests carry or zero. Each writes only AL. RET assumes ordinary stack and return state. No received bytes run during review.

Run `lean Threshold.lean` with Lean 4.19.0. [The proof](Threshold.lean) covers all 32-bit inputs given these arithmetic meanings. It also supplies witnesses for the mixed and signed errors. It does not prove the decoding, return, hardware, or calling convention. The [separate binary assembly study](https://github.com/KirtusJ/emperor-x86-64/tree/28a5514c8644de54f61d42038619972583ac4950/experiments/threshold) considers a shorter spelling outside both policies. Neither policy here was widened after submission.
