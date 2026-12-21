# EF01 · Typed byte-slice traversal on x86-64

## What a program means

The source is the exact instruction sequence, including its near return. EF01 identifies a profile in the receiver. It adds no header to the bytes and permits no relocations, alignment padding or external jumps. The receiver selects the ABI before checking. Use a byte comparison with the exact accepted input to bind a result to a file. Never execute untrusted input on the strength of this experiment.

The function takes a read-only pointer, a 32-bit unsigned length and an 8-bit initial state, in that order. The result is a 64-bit unsigned word. Bits 0–31 count events, bits 32–39 hold the final state and higher bits are zero. Each byte causes one transition and contributes either zero or one. The empty slice returns the seed in bits 32–39 and reads no data. For adjacent chunks using one implementation, feed the state of the first into the second. Across implementations, decode and re-encode with checked maps for the same table. [A working example](applications/blocks/specialization/STREAM.md) shows why equality of total counts is insufficient. Add the two counts in a width sufficient for their sum.

**Caller obligations.** Use the selected ordinary integer calling convention, valid instruction fetch, a normal near return to an authorized destination and a valid stack, including any platform-mandated caller space. Supply a stable readable range of exactly the stated logical length, without address wrap or concurrent mutation. A zero length requires no readable input address. Use a trusted entry point compatible with local control-flow protections. Assume 64-bit mode, standard flat addressing, no exceptions or interference with live state. These are conditions on the caller and machine. A raw address is no proof of authorization.

## Envelope and control flow

All bytes below are hexadecimal except for lengths in the prose. The two initial sequences are mutually exclusive.

| ABI | Initial bytes | Effect |
| --- | --- | --- |
| System V AMD64 | `48 89 F9 44 0F B6 D2 89 F2` | Copy RDI into RCX, zero-extend DL into R10D, copy ESI into EDX |
| Windows x64 | `45 0F B6 D0` | Zero-extend R8B into R10D. RCX and EDX already contain base and length |

No instruction assumes a value for unused high argument bits. The common suffix is as follows.

| Bytes | Effect |
| --- | --- |
| `31 C0 45 31 C9` | Count EAX and index R9D start at zero |
| `41 39 D1 73 p` | Compare index with length, skip to finish if unsigned index ≥ length |
| `46 0F B6 04 09` | Load the byte at RCX + R9 and zero-extend into R8D |
| body | Typed straight-line operations, B bytes |
| `41 FF C1 41 39 D1 72 q` | Increment index and compare with length. Jump to the load if unsigned index < length |
| `49 C1 E2 20 4C 09 D0 C3` | Shift R10 left by 32, combine it into RAX with OR and return |

`p = 13 + B` and `q = 256 − p` are unsigned byte encodings of opposite signed displacements. The short forward edge limits B to 114. At least two three-byte operations are necessary. The entire function occupies 35 + B bytes on Windows and 40 + B on System V. The loop never writes the length or the base. The body cannot modify the index. Both incoming edges to the load refine the index to `0 ≤ i < length`. In particular i + 1 fits in 32 bits even at the maximum length. Each 32-bit write to R9D clears its upper half. At iteration entry the count is at most i, so adding a bit never overflows. The back edge follows a new comparison. Body flags cannot determine either loop edge.

Only RAX, RCX, RDX, R8, R9, R10, R11 and arithmetic flags may be clobbered. RSP advances by eight on return. The function has no writes to memory, calls or stack locals. It performs one data read per input byte in order and a return-address read. This is an architectural claim under the instruction model. The profile makes no guarantee about transient execution, latency, interrupts or a loader.

## Body grammar and static types

Use exactly the spellings below. Decode left to right at instruction boundaries. Immediate data may include C3. The entire body must parse.

Lanes `x,y,z` take the low three-bit register encodings **0, 2 or 3** for R8, R10 and R11. The physical register with low bits 1 is the reserved index. In this table `m(x,y) = C0 + 8·y + x` is one register-only ModR/M byte, x the r/m field and y the reg field. The group digits 1, 3, 4, 6 and 7 below are literal digits. The immediate `k` is an arbitrary byte.

| Encoding | Operation | Type after the operation |
| --- | --- | --- |
| `45 89 m(x,y)` | x ← y, 32-bit copy | type of y. Only operation that may initialize a dead lane |
| `45 21 m(x,y)` | x ← x AND y, 32-bit | Bit if either operand is Bit |
| `45 09 m(x,y)` | x ← x OR y, 32-bit | Bit if both are Bit |
| `45 31 m(x,y)` | x ← x XOR y, 32-bit | Bit if both are Bit or x = y |
| `41 80 m(x,4) k` | x ← x AND k, low byte | Bit if x is Bit or k ≤ 1 |
| `41 80 m(x,1) k` | x ← x OR k, low byte | Bit if x is Bit and k ≤ 1 |
| `41 80 m(x,6) k` | x ← x XOR k, low byte | Bit if x is Bit and k ≤ 1 |
| `41 F6 m(x,3)` | x ← −x modulo 256, low byte | Byte |
| `41 80 m(x,7) k` then SET | unsigned byte comparison of x with k | SET writes Bit to z |
| `45 39 m(x,y)` then SET | unsigned 32-bit comparison of x with y | SET writes Bit to z |
| `44 01 m(0,y)` | Add y to EAX | requires Bit, consumes the sole event permission. The r/m register here is EAX |

SET must immediately follow its comparison and is `41 0F cc m(z,0)`. The six allowed condition bytes, in order `92 93 94 95 96 97`, mean unsigned <, ≥, =, ≠, ≤, >. The result may overwrite either operand. No free-standing SET, usable incoming flags or pending comparison at body exit is allowed.

At every body entry R8 and R10 are Byte and R11 is dead. A live Byte is the whole register with value 0 through 255. Bit narrows Byte to 0 or 1. Unless a narrower result is specified, the new type is Byte. Every operand read and every low-byte destination must already be live, even for a self-XOR. A low-byte instruction preserves the zero high bits only because of this precondition. The comparison and SET pair is one typing rule with two physical instructions. All unmentioned lanes keep their types. At body exit R10 supplies the next Byte, any R11 information is forgotten, and the event permission must be consumed exactly once. The rule for the accumulator is separate from lane types. It is never available as a source.

This is a conservative discipline. For example, a Byte OR 0 stays Byte even on a path where a particular application knows its value is zero. A successful type check says nothing about whether the chosen transitions count the right events.

## References and scope

The [Intel manuals](https://www.intel.com/content/www/us/en/developer/articles/technical/intel-sdm.html), [System V AMD64 ABI](https://gitlab.com/x86-psABIs/x86-64-ABI) and [Windows x64 ABI](https://learn.microsoft.com/en-us/cpp/build/x64-calling-convention) define the target. [TypeScript control-flow analysis](https://www.typescriptlang.org/docs/handbook/2/narrowing.html) illustrates narrowing from a guard. EF01 performs it at both edges to the load. Unlike a general structural type system, the profile has no casts, open records, dynamic escape or general joins. The [Linux BPF verifier](https://docs.kernel.org/bpf/verifier.html) tracks register initialization and pointer ranges across much richer control flow. Here a fixed traversal keeps those obligations local. The cost is a deliberate limit on expressiveness.
