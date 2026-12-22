# Changing a byte scanner while it runs

A log reader pauses after a carriage return. Its current machine code represents a pending match with `01`. A faster or differently encoded implementation might use `ff`. Passing the old register value to the new function can silently lose a line. This host keeps the **logical** state, checks the replacement against the receiver's requirement, and encodes the next call with the new program's map.

[Run a change](#reproduce) · [Costs and failure cases](bench/README.md) · [Host source](src/exchange.rs) · [Proof scope](https://github.com/KirtusJ/Splendida/blob/4315a21b48f1e14547f472099ec14e725eb6f2c4/docs/retained.md)

The experiment supports actual runtime changes to bounded [EF01](../SPEC.md) and [ER01](../REGISTER.md) leaf functions on x86-64 Windows and Linux. A program reads an immutable slice, returns a count and a state, and has no other intended effects. One policy is a deterministic FT01 table with up to 256 states. **Use checked data by default.** Native execution is an explicit opt-in for reviewed local programs and public data. Both paths are research implementations.

## Reproduce

Place the repositories side by side as `Emperor` and `Splendida`. Use the tested [Splendida revision](https://github.com/KirtusJ/Splendida/commit/4315a21b48f1e14547f472099ec14e725eb6f2c4). The live host is a separate Cargo package. The ordinary checkers do not depend on this loader. The examples require the [platform contract](#platform-contract).

```sh
git clone --branch experiments/checked-live-swap https://github.com/KirtusJ/Emperor.git
git clone https://github.com/KirtusJ/Splendida.git
git -C Splendida checkout --detach 4315a21b48f1e14547f472099ec14e725eb6f2c4
cd Emperor/languages/x86-64/fold/live
cargo test --offline --locked --release --all-targets
cargo test --offline --locked --release --bin live-pair all_pairs -- --ignored
cargo run --offline --locked --release --example replace
cargo run --offline --locked --release --example upgrade
cargo run --offline --locked --release --bin live-overlap -- check
```

1. [Replace](examples/replace.rs) checks a 65-byte program, consumes seven bytes, refuses a well-typed program that forgets a match, and installs a 73-byte program. The pending state survives. The final count is two after 14 bytes.
2. [Upgrade](examples/upgrade.rs) changes an alert rule in a synthetic battery log. One subscriber can adopt the new rule. Another has already seen an event on which the two definitions disagree. It stays on the older version and continues reading.
3. [Overlap](bench/overlap.rs) holds three versions for the same input `aaaababb`. Their rules count `aa`, `ab` and `ba`, giving 3, 2 and 1. A fourth version hits the capacity limit. It can be submitted again once the older readers release their references. This runs with checked tables and then with native code.

## Choosing a host

| Interface | What changes | What stays with the caller |
| --- | --- | --- |
| [Exchange](src/exchange.rs) | Owned policy and implementation, with explicit per-reader adoption | The source buffers may be discarded after preparation. No code pages are needed in data mode. |
| [Slot](src/lib.rs) | Implementation under one fixed policy | The policy must live for the slot. Each call selects its own snapshot. |
| [Catalog](src/catalog.rs) | Policy and implementation selected separately per subscriber | Borrowed policies must remain valid. This is convenient for a finite menu. |

Start an `Exchange` with a receiver-selected table and a dense implementation. Calling `allow_native` requires an exclusive mutable borrow and an unsafe platform commitment. A safe data-only exchange refuses native candidates. No failure automatically selects another implementation.

### A change in an owned exchange

1. Call `begin` with the next independently chosen requirement before authoring or selecting the candidate. The ticket captures the current generation.
2. Call `data` or `native`. Preparation reserves capacity, checks the candidate and retains its own immutable copy. A native proposal passes both the Emperor type checker and Splendida's complete state-by-byte check. Only then can a code page be requested. The host checks its sealed contents and length again.
3. Call `publish` once. Under a write lock the generation must still match. A competing winner, exhaustion or a known release fault prevents publication. The old reference is dropped outside the lock. Dropping a staged candidate aborts it.
4. A subscriber can continue or call `follow` with a specific generation. The requested version must be current at the snapshot. An earlier history is acceptable only if the targeted model can preserve every earlier event and consistently map the earlier states. A refused change leaves the old reader intact. The current version may advance again before a successful call returns.
5. Supply the expected offset on every `push`. A replay from the logical state must agree with the reported count and endpoint before the reader advances. Check `release_failed` and use `close` for final accounting. A cleanup fault after a visible publication cannot undo it. The pool blocks further admissions after it observes that fault.

Publication changes what new subscribers see. **It does not force all readers to switch simultaneously.** A subscriber may stay on an old version indefinitely. Each concurrent reader keeps its own 8 KiB set of observed state-byte pairs plus progress, a policy reference and working memory. The set can disclose which bytes were present. It discards position and multiplicity, so some trace-preserving changes require a replay from the original input.

The host charges 2 to 256 simultaneous version slots, including prepared and retired versions. A charge covers the backing through the final destructor. A failed page release leaves the pool quarantined. The tests stop a destructor after the strong count reaches zero and before refund. [Rust's field drop order](https://doc.rust-lang.org/reference/destructors.html) and [shared ownership](https://doc.rust-lang.org/std/sync/struct.Arc.html) matter here. The limit does not bound reader count, caller storage, thread stacks, allocator overhead or all process memory.

## Platform contract

Use a trusted, ordinary x86-64 process with the native ABI. The process must already permit private dynamic code. Keep all operating-system mitigations in effect. No external writer or thread may change mappings, page protections or inputs during use. Ordinary hardware decoding, cache behavior, compiler and ABI correctness, allocation, synchronization and OS calls are trusted. There is no sandbox for arbitrary code.

The [page manager](src/memory.rs) copies to a new private writable region and seals it for read and execution. It never patches a published page. [Windows](src/memory/windows.rs) uses [VirtualProtect](https://learn.microsoft.com/en-us/windows/win32/api/memoryapi/nf-memoryapi-virtualprotect) and [FlushInstructionCache](https://learn.microsoft.com/en-us/windows/win32/api/processthreadsapi/nf-processthreadsapi-flushinstructioncache). [Linux](src/memory/linux.rs) checks the [execution personality](https://man7.org/linux/man-pages/man2/personality.2.html) and uses [mprotect](https://man7.org/linux/man-pages/man2/mprotect.2.html). Refusal on a restricted host is a valid result. No API exports a callable pointer.

## Scope of verification

The independent checkers cover a selected machine model and receiver policy. The [publication theorem](https://github.com/KirtusJ/Splendida/blob/4315a21b48f1e14547f472099ec14e725eb6f2c4/proof/lean/Publication.md) assumes immutable, pinned calls. The [prefix theorem](https://github.com/KirtusJ/Splendida/blob/4315a21b48f1e14547f472099ec14e725eb6f2c4/proof/lean/PrefixChange.md) proves a sufficient transfer rule for a faithful record. Both leave the Rust implementation, processor and OS outside their conclusions. Replay compares aggregate output and carry. The modeled per-position trace follows from the checked transition rules, not from observing processor events.

This work does not replace arbitrary functions, migrate a heap, patch active frames, guarantee scheduling or address speculative leakage. A host that needs those properties has a different verification problem. For related approaches see [Kitsune's treatment of application updates](https://www.cs.umd.edu/~mwh/papers/hayden12kitsune.html), [Erlang code loading](https://www.erlang.org/docs/21/reference_manual/code_loading.html) and [LLVM ORC](https://llvm.org/docs/ORCv2.html).
