# From an FT01 table to a checked ER01 program

A receiver can require a table of behavior and allow a generator to
try different register programs. The result is a proposal. The receiver
must keep its own table and check the returned program and state encoding
against it. No search score, filename or completion marker grants authority.

[Generator](main.rs) · [First-fault construction](Columns.md) · [Processor comparison](Measurements.md) · [ER01 constraints](../REGISTER.md)

## Reproduce

Use reviewed sibling Emperor and Splendida checkouts. From this directory
in a shell with Rust (edition 2021, `slice::as_chunks` support), Cargo and
Python 3.10 or newer, create a private working directory. The following
commands use Linux executable names. On Windows use the `.exe` names.

```sh
set -eu
peer=$(cd ../../../../../Splendida && pwd)
o=$(mktemp -d)
build() { rustc --edition=2021 -Dwarnings -O -C overflow-checks=yes -C strip=none "$@"; }
build --crate-name emperor_fold --crate-type rlib ../src/lib.rs -o "$o/libemperor_fold.rlib"
build --crate-name splendida --crate-type rlib "$peer/src/lib.rs" -o "$o/libsplendida.rlib"
pair() { build -L "dependency=$o" --extern emperor_fold="$o/libemperor_fold.rlib" --extern splendida="$o/libsplendida.rlib" "$@"; }
pair main.rs -o "$o/synthesize"
pair --test main.rs -o "$o/tests"
"$o/tests" --test-threads=1
cargo build --manifest-path ../Cargo.toml --target-dir "$o/emp" --offline --locked --release --bin emperor-fold
cargo build --manifest-path "$peer/Cargo.toml" --target-dir "$o/sp" --offline --locked --release --bin splendida-fold
e="$o/emp/release/emperor-fold"
s="$o/sp/release/splendida-fold"
python3 -IBSO contract.py "$o/synthesize"
python3 -IBSO replay.py "$e" "$s"
python3 -IBSO columns.py "$o/synthesize" "$e" "$s"
```

[The tests](factor_tests.rs) include all 25 local low/high successor pairs
at each of eight positions. [Inert replay](replay.py) checks the exact
17-program inventory under both calling conventions and exercises 136
specific refusals. The interlock adds six first-fault checks. The two
[additional requests](columns.py) are regenerated separately, outside
the processor timing set. None of these commands runs a proposed program.

To add kernel replay, build the pinned Lean library once. Preserve absolute
paths when changing directory. This can take several minutes.

```sh
here=$PWD
l="$peer/proof/lean"
(cd "$l" && lake build Splendida && lake env python3 -IBSO "$here/replay.py" "$e" "$s" --kernel "$l")
(cd "$l" && lake env python3 -IBSO "$here/columns.py" "$o/synthesize" "$e" "$s" --kernel "$l")
```

## Make and check a proposal

```sh
src=programs/interlock/policy.ft01
"$o/synthesize" "$src" "$o/out" --factor
cmp "$src" "$o/out/policy.ft01"
for a in sysv windows; do
  "$e" check er01 "$a" < "$o/out/$a.bin" > "$o/typed"
  cmp "$o/typed" "$o/out/$a.bin"
  "$s" check er01 "$a" "$src" "$o/typed" < "$o/out/$a.sf01"
  "$s" check-fault 4 er01 "$a" "$src" "$o/typed" < "$o/out/$a.sf01"
done
```

The last check is specific to a policy with a receiver-selected fault
state. For ordinary policies use just the first two checks. The ordinary
search accepts `synthesize POLICY NEW_DIRECTORY`. To try a smaller budget
add `--steps 2000000 --attempts 8 --tries 2 --seed 1`.
`--from PATH er01` or `--from PATH ef01` requires a suitable existing
System V body compatible with the target. `--small` changes the objective.
`--cost IMAGE er01` reports estimates only. `--factor` replaces the search
and cannot be combined with search options.

| Boundary | Rule |
|---|---|
| Input | Canonical FT01, up to 16 states and 64 distinct column classes |
| Output | ER01 body at most 192 bytes, two ABI envelopes and SF01 witnesses |
| Defaults | Seed 1, 20 million steps, four tries, 64 first-stage attempts |
| Work | At most one billion budgeted search loop iterations including first-stage attempts |
| Publication | Require a new directory, both pairs, a table copy, `COMPLETE` written last and a successful exit |
| Status | 0 complete operation, 1 no candidate found, 2 invalid or unsupported input, 3 usage or I/O, 4 internal disagreement |

The budget is not a latency limit. Bound time and resources separately.
Use a private parent directory, regular input files, immutable receipt data
and a trusted environment. An interrupted write can leave a partial
directory. Never reuse it. There is no atomic multi-file transaction or
signature. A cost-only operation does not publish an image.

## How the methods differ

[Search](search.rs) first explores programs and state representations,
rewarding partial matches and accounting for rare outcomes. Refinement
uses a processor cost estimate that can be wrong. This follows the broad
strategy of [stochastic superoptimization](https://arxiv.org/abs/1211.0557).
The [deterministic path](factor.rs) first tries a compact representation
of a restricted first-fault table, then a two-bit construction for the
four-column family. Neither path participates in the acceptance decision.

The generator's own model compares all cells. Emperor checks the exact
native envelope and body and the driver compares its transitions with
the request. Splendida independently requires a valid representation of
every state, including unreachable ones. A successful replay concerns
only that profile and the specified semantics. The broader discipline of
[translation validation](https://pldi21.sigplan.org/details/pldi-2021-papers/5/Alive2-Bounded-Translation-Validation-for-LLVM)
is relevant here. The present contract is much smaller than LLVM IR.

A well-typed wrong answer, an unsolved search, a mismatched receipt and
an I/O failure have different meanings. A correct program need not
be fast. The [measurements](Measurements.md) include losses.
