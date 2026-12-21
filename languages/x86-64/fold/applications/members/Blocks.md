# Reducing the input to the JSON member counter

[Counter](README.md) · [Rule](Proof.lean) · [Harness](blocks.rs) · [Classifier](masks.rs) · [Raw times](block-times.csv) · [Repeat](block-repeat.csv) · [Analysis](analysis.py)

On three resident exports, a vector prepass plus the same ER01 program was faster than the scalar Rust control. Checking every contraction erased that advantage. A second Rust control using quote parity was faster still. On dense objects shortening added work. Keep this experiment separate from the ordinary reader.

## What may be removed

For a byte table, call a symbol protected if the reducer must keep it. In each maximal run of other bytes keep only its first byte. This preserves the final state and the event count on **every** input from **every** seed precisely when after any ordinary byte every ordinary byte acts as a silent self-loop. A bad pair already refutes the rule. Splendida supplies the [independent decision procedure](https://github.com/KirtusJ/Splendida/blob/3a8ac9daa874eeea330b6314bc44caceccec1fe3/src/fold/runs.rs) and [theorem](https://github.com/KirtusJ/Splendida/blob/3a8ac9daa874eeea330b6314bc44caceccec1fe3/proof/lean/Splendida/Runs.lean).

For this table, `Members.required` proves that the quote, colon and backslash must all be protected and suffice. The first ordinary byte matters. When the incoming state is an escape, that byte consumes it. Replacing all ordinary bytes with the empty word fails on an escaped ordinary byte followed by a quote. These claims concern the lexer, not parsing or validation. Shortening a valid document need not leave valid JSON.

On each full 64-byte block form a 64-bit mask M marking those three bytes, lowest bit first. Keep the set bits of `M | (M << 1) | 1`, truncating the shift. These are exactly the protected positions and the first ordinary byte after each, including a possible run at the start. More than 32 marked **output** positions triggers a full copy. Copy the final partial block verbatim. The choice of 32 is a heuristic. Independent segments can keep extra first bytes at boundaries. No padding is read.

`Members.windows_short` and `Members.system_short` connect admissible reductions of a document with a derivation in `Form` to the decoded countdown model, from seed zero on the shorter slice, with its length and address premises. The modeled trace visits the shorter slice. The Rust loop also chains 16 KiB calls through the decoded state. The general rule is independent of the starting state. The proofs assume the reduction relation. They do not verify the intrinsic implementation, ABI bridge, processor, Rust chunk management or provenance of an input document.

## Parallel prefix proof

The hybrid below needs a different argument. When no backslash is present, each quote toggles membership. An incoming escape disables the first quote and colon lane. [Splendida’s word theorem](https://github.com/KirtusJ/Splendida/blob/3a8ac9daa874eeea330b6314bc44caceccec1fe3/proof/lean/Splendida/Parity.lean) recovers the original toggle mask by taking the adjacent XOR difference of the six-shift word. This proves inclusive prefix parity including the bit 31 to 32 transition. The first lane admits a separate initial condition.

In [Proof.lean](Proof.lean), `Members.word_count` applies that lemma under **exact quote and colon bits** and **no backslash**. `Members.path_exact` composes any partition of such words and scalar fallbacks, proving the same final state and count for every seed, including empty segments. `Members.path_count` specializes the result to the member count of a structural derivation. This is a proof about the word algorithm. The vector classification, detection and Rust code are tested independently of that proof.

## Five paths

- **Scalar** is a streaming Rust lexical reference.
- **Direct** calls the same native ER01 leaf on the original slice.
- **Short** uses a 16 KiB scratch array and the reduction above, calling the leaf on the retained bytes. It trusts the mask and copy.
- **Checked** adds an independent check of each full block and its proposed reduction via Splendida. This is input checking, not an independent replay of the returned count.
- **Hybrid** uses an independent Rust bitwise count. With no backslash in a block, it masks the first byte for a pending escape and computes quote parity with six prefix shifts, then counts outside colons. It falls back to the scalar lexer for backslash blocks and the tail. This path does not run Emperor.

The three vector paths use two unaligned 32-byte loads on complete blocks after runtime AVX2 detection. See [Rust's byte comparison](https://doc.rust-lang.org/core/arch/x86_64/fn._mm256_cmpeq_epi8.html), [movemask](https://doc.rust-lang.org/core/arch/x86_64/fn._mm256_movemask_epi8.html) and [Langdale and Lemire on structural discovery](https://arxiv.org/abs/1902.08318). Without AVX2, shortening uses scalar masks and the hybrid is omitted. This study has no full-parser comparison.

## Results

Core i5-10210U, Windows x86-64, Rust 1.100.1 GNU, 21 December 2026. Median elapsed nanoseconds per **original** byte. The last column is the median of paired direct / short ratios. Values above 1 favor shortening. Retention includes full copies and tails.

| Document | Kept | Scalar | Direct | Short | Checked | Hybrid | Ratio |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Catalog | 9.11% | 2.329 | 5.569 | 0.982 | 4.517 | 0.238 | 5.682 |
| Canada | 1.57% | 1.830 | 5.765 | 0.420 | 2.852 | 0.268 | 14.859 |
| Releases | 11.83% | 3.528 | 5.857 | 1.326 | 6.029 | 0.318 | 4.480 |
| Plain, 1 MiB | 4.66% | 2.852 | 5.750 | 0.496 | 3.606 | 0.299 | 11.227 |
| Dense, 1 MiB | 100% | 2.457 | 5.349 | 5.582 | 5.772 | 0.282 | 0.931 |
| Backslashes, 1 MiB | 99.99% | 3.186 | 5.912 | 5.838 | 6.151 | 3.510 | 1.043 |

The three synthetic workloads repeat single-member objects with a long plain string, minimal numeric value or a backslash-rich string, in arrays padded with spaces. The raw record also includes 256-byte and 16 KiB sizes. Each path warmed up once. Ten cyclic rotations put each path in each position twice. Each timed group made `max(1, floor(262144 / bytes))` calls on the same data. Binding, deriving the law, allocation, file I/O, independent expected values and reporting were outside the timer. No frequency or isolation guarantee. Repeated calls to the same inputs do not estimate a population of documents. The slight backslash-case advantage won only six of ten pairs.

A [second run](block-repeat.csv) with the [portable verifier](https://github.com/KirtusJ/Splendida/blob/3a8ac9daa874eeea330b6314bc44caceccec1fe3/docs/parity.md) included in untimed preflight gave median direct / short ratios of **6.345, 17.021 and 4.813** on the same three exports. Short again beat scalar on each export, and checked again lost to scalar. The hybrid was the fastest here on all three. Absolute times changed substantially between runs. The repeat used a different build on the same host and the same documents. This is neither independent hardware replication nor holdout validation. The [first run](https://github.com/KirtusJ/Emperor/tree/b4911450025ccd8f445c9c0a59aafd9aac0b5932/languages/x86-64/fold/applications/members) predates that extra preflight.

## Replay

Use the three [pinned files](STUDY.md) in a directory named by `data`. The Python check without `--corpus` verifies table structure, order, counts, retention and all synthetic inputs. With the files it also verifies their digests and recounts the members, including duplicate names, with a separate JSON parser. Use an x86-64 Linux or Windows machine with readable executable text. From this directory set `S` to a trusted [Splendida checkout](https://github.com/KirtusJ/Splendida/tree/3a8ac9daa874eeea330b6314bc44caceccec1fe3).

```sh
set -eu
d=$(mktemp -d)
build() { rustc --edition 2021 -Dwarnings -O -C overflow-checks=yes -C strip=none "$@"; }
build --crate-name emperor_fold --crate-type rlib ../../src/lib.rs -o "$d/libemperor_fold.rlib"
build --crate-name splendida --crate-type rlib "$S/src/lib.rs" -o "$d/libsplendida.rlib"
pair() { build --cfg member_blocks --extern emperor_fold="$d/libemperor_fold.rlib" --extern splendida="$d/libsplendida.rlib" "$@"; }
pair --test blocks.rs -o "$d/test"
"$d/test"
pair blocks.rs -o "$d/trial"
"$d/trial" "$data/citm_catalog.json" "$data/canada.json" "$data/releases.json" > "$d/new.csv"
python3 -IBSO analysis.py --corpus "$data"
python3 -IBSO analysis.py block-repeat.csv --corpus "$data"
python3 -IBSO analysis.py "$d/new.csv" --corpus "$data"
```

The tests compare all three initial states, all 4,096 length-six class words across a block boundary, one- and two-position masks, tails and chunk boundaries. A separate lane test varies all 256 values at each of 64 positions. These are finite tests of the implementation. Speed and verification coverage must be evaluated separately.
