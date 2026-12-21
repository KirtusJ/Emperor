# What a count without history can establish

The [first trial](baseline.rs) uses the unchanged [EF01 profile](../../SPEC.md). It models a complete, well-typed 53-byte Windows image. It adds one for each byte outside 80–BF. Every well-formed scalar begins outside this range. All its remaining bytes lie inside. Thus concatenation gives the correct length on every valid string.

The trial passed all 1,112,064 individual Unicode scalars. It missed 64 of the 256 possible singleton streams: every lone 80–BF byte. More generally an additive stateless score cannot implement the [specified count](REQUIREMENT.md). C2 and 80 in isolation each require one, while C2 80 requires only one. This counterexample leaves open whether **some** full stateful EF01 body of at most 114 bytes exists.

[The receiver contract](contract.rs) exposes a restart with seven pending states. For an accepted continuation the next debt depends only on state. Otherwise count once and choose a restart state from the breaking byte. A straightforward implementation needs a group mask, a state substitution and a byte classifier. EF01 lacks indexed register operations. A literal choice to distinguish eight disjoint restart runs by at least one 8-byte immediate comparison per run already spends 64 bytes before composing any decisions, handling continuation constraints, emitting or updating the state. This is a design cost for that strategy and no lower bound on optimized code. Keep EF01 fixed. Try a separately named register-only experiment and charge for the extension.

## Replay

From this directory on a host with Rust and a binary-safe shell, use a fresh directory. The experiment never runs the image as host code.

```sh
set -eu
out=$(mktemp -d)
rustc --edition 2021 -O --crate-name emperor_fold --crate-type rlib ../../src/lib.rs -o "$out/libemperor_fold.rlib"
rustc --edition 2021 -O -C overflow-checks=yes baseline.rs --extern emperor_fold="$out/libemperor_fold.rlib" -o "$out/baseline"
"$out/baseline" "$out/derived.ft01"
cmp "$out/derived.ft01" scalars.ft01
```

The 287-byte [canonical table](scalars.ft01) was derived from the policy without the proposed program. Its total count is independent of the execution ABI. A state number alone is meaningful only together with this receiver's table.
