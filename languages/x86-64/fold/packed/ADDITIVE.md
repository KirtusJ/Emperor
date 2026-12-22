# Independent byte contributions for packed counters

Some P32 and P64 counters can shed their state dependency when the only requested outputs are total events and final state. The [optional Rust evaluator](../src/packed/additive.rs) makes that decision once for an already typed table. It changes neither the machine code nor the normal binding.

For every byte `x`, take the successor at seed zero plus eight times the event bit. Call that number `w[x]`. For all eight seeds `s` require

```text
next(s,x) + 8 × event(s,x) = s + w[x]
```

A mismatch reports the first offending byte and seed and the two unequal numbers. At seed seven the left side is at most 15, so each weight is at most eight. On acceptance, add the starting seed to the sum of the contributions. The low three bits recover the state and the rest give the count. Even the largest allowed input fits in 35 bits. [Splendida's criterion and proof](https://github.com/KirtusJ/Splendida/blob/229b72d5b2b566f139eb50a7de7455df45afa2bc/docs/additive.md) explain necessity, sufficiency and the difference between all seeds and reachable seeds.

Use `packed::additive::Plan::derive(&typed)` explicitly. A successful plan borrows the original program and owns 256 weights. `plan.model(seed, bytes)` preserves the existing input length limit. The [tests](../tests/additive.rs) include both layouts, both calling conventions, a full-radix carry and every isolated event-bit mutation.

## When the optimization is available

A typed table can still describe the wrong policy. Retain the separate comparison to a receiver-selected FT01 table. Check the length, seed and policy state domain before choosing an execution path. If the requirement includes event positions, the exact instruction trace, a particular load fence, or a confidentiality guarantee, do not substitute this model. It performs input-indexed Rust reads with different memory behavior. There is no automatic substitution. The proof concerns the fold equations. It does not verify the compiled Rust executable.

## One measurement

The [driver](measure_additive.rs) builds a table with weight `x` on bytes 0 through 7 and zero elsewhere. The test stream is a deterministic sequence over 0 through 5, representative of split small increments. It runs the doubly checked static P64F binding, the derived Rust plan, and a direct Rust sum specialized to the mathematical rule. All three results must agree. One input length of 60 covers ten groups of three two-byte increments.

Median nanoseconds per call on one shared Intel Core i5-10210U, Windows x86-64, rustc 1.100.1 with optimization and overflow checks. Five process launches with nine rotating measurement rounds per length give 45 observations per row. [Raw timings](additive.csv) include each derivation.

| Bytes | Linked P64F | Reused plan | Direct Rust | Derive plan once |
| ---: | ---: | ---: | ---: | ---: |
| 1 | 56.95 | 10.85 | 3.40 | 3149.22 |
| 60 | 936.35 | 105.42 | 97.99 | 3314.84 |
| 1,024 | 15529.30 | 1766.41 | 1884.77 | 3229.69 |
| 65,536 | 978993.75 | 89775.00 | 89462.50 | 3152.34 |

All hot paths exclude initial binding and validation. The linked measurement includes creating the cursor and checking the native return. P64F uses the guarded load sequence. The two host paths have different obligations. At 60 bytes, one fresh derivation costs more than a single linked call. Reuse reduced time against P64F in 45 of 45 rounds, and against direct Rust in 11 of 45. CPU scheduling and frequency were uncontrolled. This experiment measures an alternative for a narrow result contract. It gives no evidence that the x86 loop itself got faster.

## Reproduce

Run `cargo test --offline --locked --test additive` one directory above this file. To measure the fixed linked function, use x86-64 Linux or Windows with a supported linker, readable executable text, and a clean Splendida checkout at the linked commit. In this directory, with POSIX shell syntax and `SP` set to the absolute path of that checkout, use

```sh
set -eu
out=$(mktemp -d)
build() { rustc --edition 2021 -Dwarnings -O -C overflow-checks=yes -C strip=none "$@"; }
build --crate-name emperor_fold --crate-type rlib ../src/lib.rs -o "$out/libemperor_fold.rlib"
build --crate-name splendida --crate-type rlib "$SP/src/lib.rs" -o "$out/libsplendida.rlib"
pair() { build "$@" --extern emperor_fold="$out/libemperor_fold.rlib" --extern splendida="$out/libsplendida.rlib"; }
pair --crate-name emperor_linked --crate-type rlib binding.rs -o "$out/libemperor_linked.rlib"
pair measure_additive.rs --extern emperor_linked="$out/libemperor_linked.rlib" -L "dependency=$out" -o "$out/measure"
for i in 1 2 3 4 5; do "$out/measure" > "$out/$i.csv"; done
```

The combined CSV adds a one-based sample column. Public input generation, warm checks, repetitions and call boundaries are in the driver.
