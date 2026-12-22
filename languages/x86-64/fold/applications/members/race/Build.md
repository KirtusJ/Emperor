# Building the C and C++ controls

Run these commands from this directory. Both functions use the platform C ABI.
They take a pointer to `n` readable bytes, a `uint32_t` length and a `uint8_t`
state. The state is 0 outside a string, 1 inside or 2 inside with a pending
escape. The upper 32 bits of the `uint64_t` result hold the final state and
the lower 32 bits count colons outside strings. An empty call preserves the
state. Call `race_cpp` only after checking AVX2 and POPCNT.

## x86-64 Linux

Use Clang with its standard resource headers and the GNU target.

```sh
set -eu
out=$(mktemp -d)
clang --target=x86_64-unknown-linux-gnu -O3 -ffreestanding -Wall -Wextra -Werror \
  -std=c11 -c scalar.c -o "$out/scalar.o"
clang --target=x86_64-unknown-linux-gnu -O3 -ffreestanding -Wall -Wextra -Werror \
  -std=c++17 -fno-exceptions -fno-rtti -mavx2 -mpopcnt -c wide.cpp -o "$out/wide.o"
```

## x86-64 Windows with GNU Rust

These PowerShell commands use Clang 15.0.1 from Lean 4.19.0. This distribution
keeps the freestanding headers in `include\clang`.

```powershell
$lean = "$HOME\.elan\toolchains\leanprover--lean4---v4.19.0"
$cc = "$lean\bin\clang.exe"
$out = Join-Path $env:TEMP ([guid]::NewGuid().ToString())
New-Item -ItemType Directory -Path $out | Out-Null
$flags = @('--target=x86_64-w64-windows-gnu', '-O3', '-ffreestanding',
           '-Wall', '-Wextra', '-Werror', '-isystem', "$lean\include\clang")
& $cc @flags -std=c11 -c scalar.c -o "$out\scalar.o"
if ($LASTEXITCODE) { throw 'C build failed' }
& $cc @flags -std=c++17 -fno-exceptions -fno-rtti -mavx2 -mpopcnt -c wide.cpp -o "$out\wide.o"
if ($LASTEXITCODE) { throw 'C++ build failed' }
```

For either target, append `-C link-arg="$out/scalar.o" -C link-arg="$out/wide.o"`
to the benchmark's `rustc` command. The two objects are self-contained.
With a Windows distribution of Clang that includes all standard resource
headers, omit `-isystem` and its argument.

## How the controls work

[`race_c`](scalar.c) toggles on quotes and skips the byte after a backslash
inside a string. A backslash in the last position leaves a pending escape only
if the scanner is inside a string.

[`race_cpp`](wide.cpp) uses Clang vector extensions to compare two 32-byte
loads against each punctuation byte. It evaluates an entire block with integer
masks, including blocks with backslashes. Only the final 0–63 bytes use a scalar
loop. Doubling the shift distance in `parity` at each step gives each byte
the parity of all quotes through that byte.

A quote following an odd run of backslashes always leaves the scanner inside
a string. From outside, the backslashes are ordinary and the quote opens a
string. From inside, the quote is escaped. A pending byte at block entry is
consumed before finding runs. If that byte is a quote it also leaves the scanner
inside. At each such quote the carry in `sum` resets the correction to the
inverse of the local quote parity. Other positions propagate the correction.
The last byte's state and the parity of any trailing run determine whether the
next block starts with an escape pending.
