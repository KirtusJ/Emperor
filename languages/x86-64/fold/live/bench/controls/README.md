# Rust and C adjacent-pair controls

[Rust](pair.rs) and [C](pair.c) each have two builds. The original source accepts a new pair on every request. Editing one pair of literals before compiling fixes the policy for the life of that executable. Both builds loop until EOF. Neither worker loads code, calls a compiler or accepts paths. The C implementation uses C11 with a Windows-only binary stream setup. Both programs need eight-bit bytes and a target with at least 32-bit addressing.

## Binary pipes

Send the fields below consecutively, without padding, separators or a trailing newline. All integers are unsigned. All four-byte fields are little-endian.

| Direction | Fields in order | Size |
| --- | --- | --- |
| Request | `a:u8 b:u8 initialLogical:u8 length:u32 payload[length]` | 7 + length bytes |
| Reply | `count:u32 finalLogical:u8` | 5 bytes |

The maximum length is 1,048,576 bytes. State 1 means the preceding byte matched `a`. State 0 means it did not. A hit occurs when the previous state is 1 and the current byte matches `b`. The new state then records whether this byte matches `a`. In particular, `aaa` contains two `aa` hits from state 0 and three from state 1. Empty input preserves the supplied state and produces zero hits.

Send one request and read its flushed reply before sending the next. Every request supplies its own state. To continue the **same** policy across a cut, pass the previous final state as the next initial state and add the two counts. Changing `a` changes the meaning of the state bit. A new policy needs a caller-chosen initial state.

EOF between frames exits successfully. An incomplete frame, invalid state, oversized payload or fixed-pair mismatch ends the process with a nonzero status and no reply for that request. A reader may close its pipe before consuming an invalid payload. Treat partial replies and transport errors as failures.

## Build and check

Run from this directory with a Rust 2021 compiler, a GCC-compatible C11 driver and Python 3.9 or newer. The workers have no third-party dependencies. The following POSIX example builds the two parameterized workers and then the two fixed workers for `aa`.

```sh
set -eu
out=$(mktemp -d)
rustc --edition=2021 -O -C overflow-checks=yes pair.rs -o "$out/rust_param"
cc -std=c11 -O3 -Wall -Wextra -Wpedantic pair.c -o "$out/c_param"
python3 -B - "$out" <<'PY'
from pathlib import Path
import sys
from check import specialize

for ext in ("rs", "c"):
    source = Path("pair." + ext).read_bytes()
    (Path(sys.argv[1]) / ("fixed." + ext)).write_bytes(specialize(source, 97, 97))
PY
rustc --edition=2021 -O -C overflow-checks=yes "$out/fixed.rs" -o "$out/rust_fixed"
cc -std=c11 -O3 -Wall -Wextra -Wpedantic "$out/fixed.c" -o "$out/c_fixed"
python3 -IB check.py
```

The [specialization helper](check.py) requires two integers from 0 through 255 and exactly one occurrence of `b"/*PAIR*/ 256, 256"` in the original source. It replaces that entire sequence with `f"{a}, {b}".encode("ascii")`. In a fixed build the request must still carry both matching bytes.

For Windows, use `python -IB check.py --rustc rustc.exe --cc clang.exe` with a complete compiler installation. This PowerShell variant uses the tested Lean 4.32.0-rc1 Clang 22.1.4 distribution, its linker and libraries, and the MinGW headers from Zig 0.13.0. Set `$lean` and `$zig` to the two installation roots and `$rustc` to the Rust compiler path.

```powershell
python -IB check.py --rustc $rustc --cc "$lean\bin\clang.exe" --cc-flags `
  -isystem "$zig\lib\include" -isystem "$zig\lib\libc\include\any-windows-any" `
  "-L$lean\lib" -fuse-ld=lld -rtlib=compiler-rt
```

## What the controls establish

Both workers count the first byte against the incoming bit, then sum independent adjacent comparisons. This permits vectorization. Each byte contributes at most one hit, so even the largest legal request fits in a 32-bit count. The Rust loop uses explicit wrapping addition under that bound.

The check builds each language once in parameterized mode and twice with fixed literals. A sequential Python state machine checks counts and outgoing bits, including every split of a short sample for both initial states, equal pairs, binary control characters and full-size requests. Misstated pairs, short frames, bad states and excessive lengths must fail after an earlier valid reply. The test reads replies while the input pipe is still open.

The precompiled workers test whether changing the pair needs a new executable at all. Source edits and compilation belong only to the fixed-policy comparison. Pipe results include input, output and process effects. These finite tests assume trusted local source, compilers and runtimes. They do not certify machine code, establish a speed ranking or test a general policy language.
