# Interrupt frames during a boot

Enabling interrupts before entering a clearing loop does not exclude asynchronous service during the loop. The [STI instruction](https://www.intel.com/content/www/us/en/developer/articles/technical/intel-sdm.html) can defer recognition of maskable interrupts through the next instruction when IF was clear. A keyboard call may consume a buffered key or wait for one. See the [SeaBIOS keyboard queue](https://github.com/coreboot/seabios/blob/master/src/kbd.c). A sequence of BIOS calls is insufficient to infer how many hardware interrupts ran. [The conditional budget](Interrupts.lean) specifies which bytes belong to this model.

The [invariant](README.md) charges the monitor up to 16 bytes below 7C00h, including the processor's entry frame for a software interrupt. How much stack does the machine need?

The test observes a boundary where those two questions have different answers. In four boots, the lowest SP at entry to a handler was 7BF0h with SS = 0. During subsequent firmware instructions, samples with SS = 0 reached 7BEAh. Other samples had SS = E83Ah or D900h. **The 16 bytes would be insufficient as a budget for the firmware.** A stack segment change also makes a comparison of SP alone meaningless.

The [firmware comparison](../Firmware.md) varies both the system and video BIOS. The interrupt-frame prediction survived all four pairs. The observed firmware stack-segment switches depended on the pair.

## Reproduction

The [observer](frames.rs) runs inside the host emulator. Use a trusted local QEMU and GLib. Read the source before building. Never load a received plugin. Failures in this optional native diagnostic can affect the host process. The monitor is the single exact [read-only sector](../receipt.py) on an emulated floppy, with networking disabled.

The tested configuration was Windows x86-64, Rust 1.100.1 GNU and its rust-lld, QEMU 11.1.0 (v11.1.0-12130-ge470268ff4 with plugins enabled), SeaBIOS 1.16.3, one virtual CPU and TCG. The plugin assumes the [API 7 declarations](https://github.com/qemu/qemu/blob/v11.1.0/include/plugins/qemu-plugin.h) and the [GLib array](https://docs.gtk.org/glib/struct.Array.html) and [byte array](https://docs.gtk.org/glib/struct.ByteArray.html) interfaces. The checked header digest appears in the [earlier store investigation](../TRACE.md). The register handles come from the CPU initialization callback. Only opaque handles are retained when freeing the array. This code does not support multiple CPUs.

Select the emulator and ROMs as in [the boot instructions](../README.md). The [host code](../machine.py) stages the plugin with a `.dll` suffix on Windows, `.dylib` on macOS and `.so` elsewhere. The filename checks use inert files and do not establish compatibility with other QEMU builds. From the repository root with PowerShell, use these import libraries for this particular distribution.

```powershell
$work = New-Item -ItemType Directory -Path (Join-Path ([IO.Path]::GetTempPath()) ([guid]::NewGuid().ToString()))
$q = @("LIBRARY qemu-system-x86_64.exe", "EXPORTS")
$g = @("LIBRARY libglib-2.0-0.dll", "EXPORTS")
foreach ($line in Get-Content os/invariant/frames.rs) {
    if ($line -match '^    fn (qemu_plugin_\w+)\(') { $q += $Matches[1] }
    elseif ($line -match '^    fn (g_\w+)\(') { $g += $Matches[1] }
}
$q | Set-Content -Encoding ascii "$work/q.def"
$g | Set-Content -Encoding ascii "$work/g.def"
foreach ($f in "q","g") {
    rust-lld -flavor link /lib /machine:x64 "/def:$work/$f.def" "/out:$work/$f.lib"
    if ($LASTEXITCODE) { throw "import library failed" }
}
rustc --edition 2021 --crate-type cdylib -D warnings -O -C panic=abort -C overflow-checks=yes -C "link-arg=$work/q.lib" -C "link-arg=$work/g.lib" os/invariant/frames.rs -o "$work/frames.dll"
if ($LASTEXITCODE) { throw "plugin build failed" }
python -IBSO os/invariant/frames_test.py "$work/frames.dll"
```

## Observation and rejection

[The test](frames_test.py) enters `A/=` after the prompt, waits for the displayed page byte and checksum, and quits through QMP. The page should remain zero. Events refer to the point **before** dispatch. The instrumentation calls read interfaces only. It records PC, SS, the low word of RSP, CS and DS. It begins at the monitor's offset 0Ah with CS = 0. This test makes no claim for another entry alias or a different memory map.

* For each monitored INT site, count the active words from the path taken. Expect a keyboard request with zero words, and one of two to five live words at the teletype request. The greatest depth occurs during the first hexadecimal digit of the checksum.
* Associate the next sampled dispatch with the interrupt vector from the guest IVT. Check the handler's CS and address, and a six-byte drop in SP with SS unchanged. Read three little-endian words only inside 7BF0h–7BFFh. Check the saved IP and CS and bit 1 of FLAGS. No equality of all flag bits is inferred.
* Sample up to 16 subsequent block entries and check the return site's segment registers and stack pointer. The final keyboard request is still pending when the guest is stopped.

Each run observed 12 display requests through C000:5606 and 4 keyboard requests through F000:E82E. All 16 frame comparisons and 15 continuation checks agreed. Each run gave 256 extra firmware samples. Nine altered logs, including a wrong return word, an incorrect stack depth and an extra continuation, failed analysis. The log must stay below 2,048 lines. The test also requires that the deeper stack and segment change were actually witnessed. Other firmware or scheduling may fail that observation requirement.

[QEMU's instrumentation contract](https://www.qemu.org/docs/master/devel/tcg-plugins.html) limits what a callback establishes. An instruction seen before dispatch need not retire. The virtual memory read is a sample, and the selected block entries are far from a full stack trace. Segments and stack contents are observed through emulator interfaces. There is no inference about a physical processor, the identity of every firmware function, total stack capacity, or all eventual returns.
