# ER01 · Register tables for x86-64 scans

ER01 is an opt-in profile for immutable byte slices. It adds three packed integer operations, a countdown traversal and longer relative branches. The program is the complete literal instruction sequence. There is no text or object-file parser, implicit fallback, relocation pass, JIT or runtime interpreter. The type checker analyzes bytes offline. **Do not execute a supplied program.** The [native example](applications/utf8/README.md) uses separately bound, reviewed functions.

## Receiver and types

Callers choose the ABI and profile before checking. The API is [`register::check(abi, image)`](src/register.rs). The distinct `register::Typed` view borrows the exact bytes and exposes the type after every rule. The CLI accepts `emperor-fold check er01 windows` or `emperor-fold check er01 sysv` on a binary pipe. Success writes the original bytes. `explain` instead writes the type derivation. Omitting `er01` selects [EF01](SPEC.md), even when the new checker would accept.

[EF01's interface, ordinary instruction rules and caller obligations](SPEC.md) apply unchanged. In particular, the low 32 return bits contain the count and the next byte is the final state. Each iteration starts with X = R8D and Y = R10D typed as unsigned bytes, and Z = R11D uninitialized. All three must obey the same rules for refinement to a bit, initialization before use and one consumption of a proven bit as an event. The compound rules below add three ways to write a lane. No branch may enter an operation. Each result has a defined zero high part. No rule may depend on incoming flags or RCX. Physical register names have no authority over external pointers.

A static check establishes the shape and type conditions. To check the actual transitions, give [Splendida](https://github.com/KirtusJ/Splendida) the independent FT01 policy, same ABI, exact image and SF01 representation witness. No Unicode or other application rules belong in the instruction checker.

## Exact envelope

All literals in the grammar are hex bytes. Write integers in little-endian order. Let B be the byte length of the body, 6 through 192. The body contains at most 64 rules, each at least three bytes. Let D = 15 + B. Displacements are signed 32-bit integers from the next instruction.

| Part | Required bytes | Effect |
| --- | --- | --- |
| Windows entry | `49 89 C9 45 0F B6 D0` | RCX → R9, zero-extend R8B into R10D |
| System V entry | `49 89 F9 44 0F B6 D2 89 F2` | RDI → R9, zero-extend DL into R10D, ESI → EDX |
| Gate | `31 C0 85 D2 0F 84 <D:i32>` | Zero EAX and skip to finish if EDX is zero |
| Read | `45 0F B6 01` | Zero-extend the byte at R9 into R8D |
| Body | B bytes | Ordinary rules or the compound rules below |
| Loop | `49 FF C1 FF CA 0F 85 <-D:i32>` | Increment R9, decrement EDX and return to Read if EDX is nonzero |
| Finish | `49 C1 E2 20 4C 09 D0 C3` | Pack state and count and return |

Choose one entry. The whole image has B + 40 bytes for Windows or B + 42 for System V. It clobbers only RAX, RCX, RDX, R8–R11 and arithmetic flags before the near return. The caller must supply a valid readable immutable range, correct ABI and stack, valid code entry and return, and interference-free execution. The latch reads ZF from the decrement. Its input is always positive. Decrementing 1 exits the loop, so even an end exactly at 2⁶⁴ may wrap the pointer only **after** its final access. There is no access when the length is zero. Before iteration i the tally is at most i. Its final bound is the input length, which fits in u32. No writes, indexed table reads, stack locals or calls occur.

## Bank selection

A bank is 19 + 18N bytes for 1 ≤ N ≤ 8.

| Bytes | Meaning |
| --- | --- |
| `41 BB 00 00 00 00` | Initialize Z and the upper half of R11 to zero |
| `41 80 F8 <cut:u8> 48 B9 <word:u64> 4C 0F 43 D9` | Repeat N times in strictly increasing cut order. Unsigned X ≥ cut selects word |
| `44 89 C1 C1 E1 02 49 D3 EB 41 83 E3 0F` | Select nibble X mod 16 from the last selected word |

The initializing write is mandatory. MOV of the constant does not disturb the unsigned comparison used by CMOVAE. The 64-bit right shift uses the low six count bits. Nibble zero is least significant. Z acquires type Byte. X and Y are unchanged.

## Window predicate

The following 52 bytes set X to a Bit. Y and Z are preserved.

```text
44 89 C1 81 E9 <base:u32> 81 F9 <width:u32> 45 19 C0
41 81 E0 <mask:u32> C1 E9 <d:u8> C1 E1 03 41 D3 E8
44 89 D1 83 E1 07 41 0F A3 C8 41 0F <cc:u8> C0 45 0F B6 C0
```

Require d from 0 to 6, width = 4 × 2ᵈ and base + width ≤ 256 in mathematical integers. Only cc = `92` (hit) or `93` (miss) is valid. A hit requires base ≤ X < base + width and a set bit at index `8 × floor((X − base)/2ᵈ) + (Y mod 8)` of mask. Bit zero is least significant.

SUB computes a wrapping difference. The unsigned CMP sets borrow exactly inside this window. SBB on one register replicates the borrow, so the masked word is zero outside the range, regardless of the subsequent shift. Inside the range the four shift amounts are 0, 8, 16 and 24. Register BT reads bit Y mod 8. SETB or SETAE consumes carry and MOVZX restores the zero extension.

## State substitution

`44 89 D1 C1 E1 02 41 BA <word:u32> 41 D3 EA 41 83 E2 0F` replaces Y with nibble Y mod 8 of word, using the low five bits of the shift count. Y acquires type Byte. X and Z are preserved. This rule is 19 bytes long.

## Scope and sources

The limited register capacity, eight cuts and body bound are design choices. A 256-entry table in memory would require a second authorization and address proof. Packed constants keep one input read per iteration at the price of extra instructions and smaller tables. This does not establish a timing or microarchitectural guarantee.

Instruction and calling convention references include the [Intel manuals, volumes 1 and 2](https://www.intel.com/content/www/us/en/developer/articles/technical/intel-sdm.html), [Windows x64 calling convention](https://learn.microsoft.com/en-us/cpp/build/x64-calling-convention) and [System V AMD64 ABI](https://gitlab.com/x86-psABIs/x86-64-ABI). The independent decoded model trusts the byte-to-operation interpretation. Type facts and a policy certificate cannot replace validating that interpretation and the actual linked entry.
