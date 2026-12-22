# Counting completed delimiter pairs across chunks

The [task](REQUIREMENT.md) requires distinguishing four states, including two kinds of partial delimiter. The [study](../../STUDY.md) fixes the type checker, proof checker, language, formats, search and induction **before** choosing this example. The same rules accepted this [Windows leaf](windows.bin) and [System V leaf](sysv.bin). The [timings and costs](RESULTS.md) include a performance loss against Rust.

## How the receiver reads the result

The 53 bytes of [blocks.ft01](blocks.ft01) express the four rows in the requirement. The receiver must select this table independently. The program author cannot authorize a different policy. Each [Windows](windows.sf01) or [System V](sysv.sf01) certificate takes ten bytes. It specifies an encoding of the four states. A successful Splendida check establishes the transition and event for every representative and every byte under its instruction model.

| Abstract state | Stored byte | Meaning |
| ---: | ---: | --- |
| 0 | 0 | Outside |
| 1 | 2 | Outside with a pending slash |
| 2 | 4 | Inside |
| 3 | 5 | Inside with a pending star |

Carry the stored byte in result bits 32–39 into the next call. Add counts in a sufficiently wide type. Only those four input values have an assigned meaning. The [binding](fixed.rs) maps the state back to its abstract number before returning. No state alone denotes a completed span.

## Program construction

The 113-byte body starts with a byte `x` in R8D, a stored state `s` in R10D and a dead scratch register R11D. It uses only [EF01](../../SPEC.md) rules.

1. Copy `x` to make the entire scratch register live. Compare the input with slash and AND the resulting bit with `s`. Only a slash from state 3 produces 1. Add that bit to the count.
2. Turn the bit into a byte mask, zero on completion and 255 otherwise. AND both `s` and `x` with it. A closing slash is consumed once and cannot also start a span.
3. Form `v = s | [x = slash] | (8 · [x = star])`. Only `0,1,2,3,4,5,8,10,12,13` can arise from valid seeds.
4. Construct the next byte from three disjoint bits. The low bit is `[v ≥ 12]`, bit 1 is set when `(v & 5) = 1`, and bit 2 when `(v & 4) ≠ 0` or `v = 10`. Together they encode the next state.

For example, changing the threshold in step 4 to 13 preserves every type and the immediate event bit. Starting inside, the byte star then loses the pending star. From state 0, `/**/` counts as zero. [The test](verify.rs) checks this rejection as data only. In a second control, changing the destination of the initial copy leaves high bits dead. The type checker rejects the latter change.

## Reproduce with no executable inputs

Use reviewed checkouts of Emperor and [Splendida](https://github.com/KirtusJ/Splendida/tree/9b90bb54d1baa71a27dc99ef0523390b3bc59e76) side by side and a POSIX shell. Run in this directory. The core Rust builds require no external crates. The following commands use fresh output directories under the ignored Cargo target. Use an empty directory for results. For Windows use byte-preserving redirection or [the subprocess harness](process.py).

```sh
set -eu
here=$PWD
peer=$(cd ../../../../../../Splendida && pwd)
out=$here/../../target/blocks
mkdir -p "$out"
cargo build --locked --offline --release --manifest-path ../../Cargo.toml --target-dir "$out/em"
cargo build --locked --offline --release --manifest-path "$peer/Cargo.toml" --target-dir "$out/sp"
for a in windows sysv
do
  "$out/em/release/emperor-fold" check "$a" < "$a.bin" > "$out/$a.out"
  cmp "$a.bin" "$out/$a.out"
  "$out/sp/release/splendida-fold" prove "$a" blocks.ft01 "$a.bin" > "$out/$a.sf01"
  cmp "$a.sf01" "$out/$a.sf01"
  "$out/sp/release/splendida-fold" check "$a" blocks.ft01 "$a.bin" < "$a.sf01"
done
python3 -IBSO report.py
```

The independent [Lean theorem](https://github.com/KirtusJ/Splendida/blob/9b90bb54d1baa71a27dc99ef0523390b3bc59e76/proof/lean/Splendida/Blocks.lean) interprets this particular table and proves a progress inequality for every starting phase. Each byte adds at most one unit of progress. Completion spends four. Thus `4 × count + final phase ≤ length + starting phase`. Equality is possible on repetitions of `/**/` from phase 0. The phase is the **abstract index**, not its stored byte.

For optional kernel replay, first follow [the Lean build instructions](https://github.com/KirtusJ/Splendida/blob/9b90bb54d1baa71a27dc99ef0523390b3bc59e76/proof/lean/Streaming.md) for `Splendida.CheckedRun`. Then from the same shell run the following. A positive receipt is `SR01`, ABI byte 1 or 2, image length as one byte, table length in two little-endian bytes, certificate length as one byte, then the exact image, table and certificate. Compare the contents. A file of the right size alone is insufficient.

```sh
(
  cd "$peer/proof/lean"
  lake env lean -s 64000 Splendida/Blocks.lean
  for a in windows sysv
  do
    lake env lean -s 64000 --run FoldReplay.lean "$a" "$here/blocks.ft01" "$here/$a.bin" \
      < "$here/$a.sf01" > "$out/$a.sr01"
  done
)
```

The kernel checks the formal claim on literal inputs. It does not prove that the two Rust implementations or the processor implement that formal model. The integrity of the toolchain, caller, instruction model, stable memory and linkage remain assumptions.

## Optional fixed native experiment

This step calls two functions from [fixed.rs](fixed.rs) in a trusted build on x86-64 Windows or Linux. Review [windows.bin](windows.bin) and [sysv.bin](sysv.bin) before building. These fixtures supply the linked functions at compile time. The [link checks](../../LeafBindings.md) compare addresses, extents and bytes before the first call. Both conventions can be exercised on one host. The timed native pair uses only the host's convention.

```sh
rustc --edition=2021 -O -Dwarnings -C overflow-checks=yes --test reference.rs -o "$out/reference"
"$out/reference"
rustc --edition=2021 -O -Dwarnings -C overflow-checks=yes --crate-name emperor_fold \
  --crate-type rlib ../../src/lib.rs -o "$out/libemperor_fold.rlib"
rustc --edition=2021 -O -Dwarnings -C overflow-checks=yes --crate-name splendida \
  --crate-type rlib "$peer/src/lib.rs" -o "$out/libsplendida.rlib"
for tool in verify measure
do
  rustc --edition=2021 -O -Dwarnings -C overflow-checks=yes "$tool.rs" \
    --extern emperor_fold="$out/libemperor_fold.rlib" --extern splendida="$out/libsplendida.rlib" \
    -o "$out/$tool"
done
"$out/verify"
"$out/measure" paired > "$out/paired.csv"
"$out/measure" receiver > "$out/receiver.csv"
cp "$out/em/release/emperor-fold" "$out/sp/release/splendida-fold" "$out/"
python3 -IBSO process.py "$out" sysv > "$out/process.csv"
python3 -IBSO report.py "$out"
```

On Windows use `.exe` extensions, `windows` for the process test and, for unstripped GNU builds with COFF symbols, run `python -IBSO linked.py path/to/test.exe` on both outputs before calling them. [linked.py](linked.py) checks symbol offsets, executable section bounds and exact bytes in the local files using [the PE format](https://learn.microsoft.com/en-us/windows/win32/debug/pe-format). It says nothing about later changes to the files or memory. It does not check Linux ELF linkage.

## A second implementation

The [shorter state encoding](specialization/README.md) keeps the original policy. It illustrates why a preserved count does not suffice for exchanging an unfinished state between implementations. The two timings and their comparison protocols are separate.
