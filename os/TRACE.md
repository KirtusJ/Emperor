# Attributing memory writes in the virtual machine

This optional diagnostic is separate from the boot image. The first whole-memory comparison failed. Treating every address above C0000h as immutable was incorrect on this platform. Even a [control sector](reference/control.s) that only echoes and displays zeros changed data in that region. The two runs did **not** change exactly the same addresses. We have retained this finding.

## Evidence

In one sampled run, 45 addresses in the upper region varied under the control and 130 under the monitor. We investigated the difference with a Rust [QEMU plugin](trace.rs). It requests memory-write callbacks under TCG beginning with the first monitor page store, without reading guest data. It logs the instruction address, destination and access width. The machine remains in real mode. It uses a single virtual CPU and has no network, disk access beyond the virtual read-only floppy, or host device passthrough.

During the first instrumented trial we read 21,256 write records before closing QEMU. We found 256 initialization stores and four deposits into the page. There were no observed writes to the sector. All 12 observed writes in E8C00h–E8CFFh came from instructions in the F7000h, F8000h and FF000h firmware regions. The attribution depends on the emulator and is limited to the callbacks observed. The [QEMU plugin documentation](https://www.qemu.org/docs/master/devel/tcg-plugins.html) discusses instrumentation coverage. Do not infer complete capture of DMA, firmware internals or all possible helper effects.

The [repeatable diagnostic](trace_test.py) uses the same input and waits for QEMU to exit before analyzing its log. A repeat recorded 21,132 writes with the same page history and no E8Cxx writes. Across those two runs the observed upper addresses fell in five 256-byte windows starting at E8500h, E8600h, E8C00h, E8D00h and E8E00h. The [SeaBIOS code](https://github.com/coreboot/seabios/blob/rel-1.16.3/src/stacks.c) uses an extra stack, with [firmware variables](https://github.com/coreboot/seabios/blob/rel-1.16.3/src/malloc.c) that can be relocated. We have not assigned every observed location to a firmware symbol.

We then fixed those five windows for a **separate, platform-specific** snapshot check and reran the full trial. The control changed 100 upper addresses and the monitor 117. The 17 additional addresses were inside the observed windows. This narrower check passed. It cannot establish that every write within an allowed window was legitimate. The original stricter comparison still failed.

## Reproduction

The [record counter](trace_limit.rs) stops incrementing at 200,000 slots. To check it independently from the emulator in the `os` directory, use a fresh output directory and run the following.

```sh
mkdir out-trace
rustc --edition=2021 -Dwarnings -Coverflow-checks=yes --test trace_limit.rs -o out-trace/limit
out-trace/limit
```

Use a trusted QEMU 11.1.0 build with TCG plugins enabled. This diagnostic runs locally compiled native code in the host emulator. Build the plugin yourself from reviewed source and never point the test at a received library. The declarations are for [plugin API 7](https://github.com/qemu/qemu/blob/v11.1.0/include/plugins/qemu-plugin.h). The header inspected had SHA-256 `335d4e472067e914add598b60d1f7cf0dc029cd48f62f66656d6a88c54d8d9f9`.

The following commands use PowerShell in the os directory, Rust 1.100.1 for the Windows GNU target and its rust-lld on PATH. They target the name `qemu-system-x86_64.exe`. A first attempt relying on automatic import library generation failed when the packaged dlltool could not launch its assembler. The explicit import library worked.

```powershell
$work = New-Item -ItemType Directory -Path (Join-Path ([IO.Path]::GetTempPath()) ([guid]::NewGuid().ToString()))
$exports = Get-Content trace.rs | ForEach-Object {
    if ($_ -match '^    fn (qemu_plugin_\w+)\(') { $Matches[1] }
}
@("LIBRARY qemu-system-x86_64.exe", "EXPORTS") + $exports | Set-Content -Encoding ascii "$work/qemu.def"
rust-lld -flavor link /lib /machine:x64 "/def:$work/qemu.def" "/out:$work/qemu.lib"
if ($LASTEXITCODE) { throw "import library failed" }
rustc --edition=2021 --crate-type=cdylib -D warnings -C panic=abort -C "link-arg=$work/qemu.lib" -O trace.rs -o "$work/trace.dll"
if ($LASTEXITCODE) { throw "plugin build failed" }
python -BS trace_test.py "$work/trace.dll"
```

Select QEMU and its firmware as described in the [operator instructions](README.md). The experimental recorder has an upper limit of 200,000 entries. Reaching it fails analysis. Clock timing and builds can change the number of entries. Reassess the windows on a different firmware version.
