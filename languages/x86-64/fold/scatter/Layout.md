# EW01 machine contract

[Run and replay](README.md) · [Encoder](../src/scatter.rs) · [Structural transfer](https://github.com/KirtusJ/Splendida/blob/3a8ac9daa874eeea330b6314bc44caceccec1fe3/src/fold/scatter.rs)

The caller chooses an ABI and a separately checked EF01 count program. EW01 retains its straight-line body. A single insertion immediately before the decoded `ADD EAX,bit` observes the very bit that will be counted. Emission may precede further state updates. Both receivers check an instruction boundary. A search for a literal byte inside the body is insufficient.

## Leaf interface

`u64 invoke(const Frame *frame)` uses the platform's ordinary integer argument convention. The System V entry copies RDI to RCX. Windows uses RCX directly. Each entry begins with ENDBR64. The only registers written are RAX, RCX, RDX, R8–R11 and arithmetic flags. No calls, pushed registers, local stack frame, exception handling, shared writable state or retained pointers are present. RET consumes the caller's return address. The [Windows ABI](https://learn.microsoft.com/en-us/cpp/build/x64-calling-convention) and [System V AMD64 ABI](https://gitlab.com/x86-psABIs/x86-64-ABI) remain caller obligations.

| Byte | Field | Required extent |
|---:|---|---|
| 0 | `*const u8` | n immutable input bytes |
| 8 | `*mut u32` | c slots reserved exclusively for this call |
| 16 | c, unsigned 32-bit | In slots, never bytes |
| 20 | n, unsigned 32-bit | In bytes |
| 24 | seed, unsigned byte | Machine representative of a permitted logical state |
| 25 | Seven bytes | Reserved, zero in the wrapper |

All three regions are live, distinct, properly aligned, nonwrapping and disjoint from executable text and active ABI storage. The 32-byte frame is private and immutable. The Rust wrapper supplies non-null pointers even for empty slices, refuses inputs over `u32::MAX` and clamps larger destination lengths to the most a call could use. Input and output are ordinary memory. Concurrent mutation, device reads and aliasing are outside the model.

## Decision and effects

R9D is the zero-based byte index, R10D the state, R8D the input register and R11D scratch. RAX contains the number of prior events. The source's static analysis treats scratch as dead at the top of each round, and checks all reads even when the host happens to clear it. The count register has no other data-flow role in the body. The seed, index, count and scratch reset at pass entry.

* If `n ≤ c`, every possible event fits. Start directly with the destination address in RDX.
* Otherwise RDX is zero. Traverse without writes. If more than c events occur, return `2^63 + count`. All output slots are unchanged. For no events, return the state and count directly. Otherwise load the destination and restart the same loop. A null nonempty destination reaches the refusal exit rather than repeating forever. A caller passing such a pointer violates the interface.
* The event store requires a writing pass, a set event bit and `count < c`. It writes the current index to the four bytes at `output + 4 × count`. All three branches bypass the store on failure and rejoin at the same original ADD. No flag can flow into a subsequent unpaired consumer. The guard never drops an event if the two passes replay the same immutable transition system from the same initial state.
* On success return `(final_state << 32) | count`, where the state occupies eight bits. The written prefix contains every event index in order. All remaining slots have their original values. The frame is unchanged on both paths.

The unsigned loop bound permits at most `2n` visits, one read per visit and at most `min(n,c)` stores. Even when `n = 2³²−1`, the last increment produces n, never n+1. The largest exclusive byte offset for an output slot lies below 2³⁴. Pointer validity and nonwrapping base addition remain separate assumptions.

## Platform boundary

The [static integration](index.rs) checks the symbol alias address, exact extent and both receiver decisions before use. The alias lengths are declarations about the toolchain. Changing linked assembly demands renewed binary inspection. Integrity of the loader, text mappings, compiler, return address and platform are assumed. No checked file becomes callable. The fences precede the input path and the guarded store. This does not certify serialization on a particular CPU or resistance to cache, prediction, timing or fault attacks. Output length and event positions are intentionally visible. A short return has the specified no-write effect. An asynchronous fault or a failed post-call comparison does not promise rollback.

[Lean proofs](https://github.com/KirtusJ/Splendida/blob/3a8ac9daa874eeea330b6314bc44caceccec1fe3/proof/lean/Splendida/Slots.lean) concern mathematical traces and guarded slots. They do not certify the Rust parser or connect an ISA model to those traces for every input. The [independent decoded comparison](oracle/README.md) and processor trials are finite evidence.
