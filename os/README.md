# Emperor · Pure Binary OS

[**Boot sector · 512 bytes**](pbos.bin) · [Receiver plan](PLAN.md) · [Memory investigation](TRACE.md) · [Control and stack bounds](invariant/README.md) · [Firmware comparison](Firmware.md) · [Adding a query command](query/README.md)

This experimental system boots into a resident, interactive monitor. It lets you write and inspect 256 bytes and calculate their sum. The entire delivered file is **one raw sector**, including the boot signature. It contains no filesystem, loader for applications, networking, interpreter for user code or persistent storage. It is an experiment in binary authorship and checking on a virtual PC.

## Run in QEMU

Use only a disposable virtual machine. Do not write this file to a physical device. Obtain the expected bytes or digest through a trusted channel. A copy of the digest distributed alongside a replacement cannot authenticate it.

```text
d7b866bc849aa2e49a5675709ee80d50074d17cebb2eaff04493acfcee8a864b  pbos.bin
```

From this directory on a machine with GNU tools, `sha256sum pbos.bin` should print the value above. In PowerShell use `Get-FileHash -Algorithm SHA256 -LiteralPath .\pbos.bin`. After comparison, the following starts an interactive virtual machine with standard VGA and a read-only floppy. The tests used the same device settings with a headless display and automated keystrokes. Use a QEMU installation with SeaBIOS and VGA firmware available.

```sh
qemu-system-x86_64 -machine pc,accel=tcg -cpu qemu64 -m 32M -nodefaults -no-user-config -no-reboot -nic none -monitor none -serial none -parallel none -device VGA -boot order=a,strict=on -drive if=floppy,format=raw,file=pbos.bin,readonly=on
```

The file needs no build step, companion file, runtime library or additional disk image. QEMU and a compatible legacy BIOS provide the machine. It uses 16-bit x86 real mode. This is separate from the [x86-64 language](../languages/x86-64/README.md).

## At the prompt

Type uppercase hexadecimal digits. The monitor remembers the last two. Colon selects a cell, period writes, slash reads and equals displays the sum. Reading and writing advance to the next cell, wrapping after FF. There is no backspace. Retype both digits to correct a value. Actions occur immediately. Enter just starts a new line.

| Type in order | What to look for |
|---|---|
| `00:41.42.=` | Two bytes written, sum `0083` |
| `00:42.41.=` | The same sum `0083` after swapping the two bytes |
| `00://` | Readout `/42 /41 `, including the echoed slash keys |
| `FF:AA.BB.FF://` | The last cell and first cell now hold AA and BB |

Ordinary printable characters echo even when ignored. Only digits and uppercase A through F change the value. The example illustrates why the sum cannot establish that the bytes are in the right places.

## What was checked

The author proposed a design and instruction choices. A separate receiver fixed the [symbolic encoding](reference/monitor.s) and expected sector [before submission](https://github.com/KirtusJ/Emperor/commit/e7ce458865482e1a762c0e47727fed0cec4efe12). The author then supplied a hand-encoded table of 183 bytes, 327 explicitly specified zero bytes and 55 AA. The file is a direct transcription of that table. The reference did not produce the submitted file. It shares the author's design, so a common design mistake can survive comparison.

| Check | Evidence and limits |
|---|---|
| Whole file | Identical to separate LLVM and [GNU](https://github.com/KirtusJ/Emperor/actions/runs/50749933597) builds. All 130,560 single-byte substitutions changed the digest. |
| Static inspection | 89 instructions. Two explicit store sites outside the stack. BIOS calls at 1Dh and B3h. The CDh at 4Dh is part of a jump displacement. A scan for byte pairs misclassified it. |
| Instruction emulator | All 256 key codes from one state. Another 9,513 keys for each of two entry segments. Checked the page, text, index and value after each key. Both address-selector controls and the hexadecimal boundary control were detected. Interrupts were stubbed. |
| Firmware boots | QEMU 11.1.0 TCG, SeaBIOS 1.16.3 Debian build, read-only, unpadded. Three monitor boots, 557 keys total, 12 checkpoints. Compared the visible text and whole data page, including all FF and wraparound. A separate control received the same sequences. |
| Memory | The original strict snapshot rule **failed** in firmware memory. [Store tracing](TRACE.md) on separate runs found only the page and stack written by monitor instructions among the observed stores. |
| Arithmetic | [Lean](Page.lean) checks page isolation, wraparound and the 65,280 maximum sum in a functional model. The binary-to-model correspondence is manual. |

These checks provide no hardware, firmware or general security assurance. The monitor assumes that BIOS calls return normally and preserve DS, SS, SP, DX and pending return addresses. Firmware handlers may use the stack. The analysis assumes an intact interrupt table, reserved workspace, normal firmware operation and a stable local copy. The sampled tests do not cover every sequence, every handler or every executed instruction. The wrong-read and wrong-write tests change locally defined bytes **only** in a controlled instruction emulator. No rejected submission is booted.

The emulator compares with a [second implementation](oracle.py) supplied from the key table alone. The [boot test](boot_test.py) uses the [first model](model.py). They share the same intended contract. Agreement does not check whether the contract itself is right.

The [abstract model](invariant/README.md) separates address confinement from correct initialization. A byte change can leave 255 cells untouched while satisfying the bound. The [frame test](invariant/Frames.md) also shows why the processor's software interrupt frame cannot stand in for all firmware stack use.

## Repeat the tests

Run on a trusted checkout. All testing tools remain outside the sector. For GNU assembly use an x86 Linux environment with binutils. The Windows run used Python 3.14.7, Capstone package 5.0.9 (library 5.0.7), Unicorn 2.1.4 and Lean 4.19.0.

```sh
sh regenerate.sh
python -BS receipt.py
python -BS change_test.py
python -B decode.py
python -BO decode_test.py
python -IBSO host_test.py
python -B emulate.py
lean Page.lean
# Set QEMU_ROM to the directory containing the five pinned files first.
python -BSO boot_inputs_test.py
python -BSO boot_test.py
```

The [decoder controls](decode_test.py) keep the checked sector on disk unchanged. The decoder requires the ten startup bytes, rejects legacy prefixes using both the encoding and Capstone details, and checks all four explicit byte accesses through BX. It excludes segment overrides even on loads. These checks supplement the exact receipt.

The [host controls](host_test.py) use temporary files and simulated QMP streams. They check image argument quoting, ROM preflight, cleanup on failure, plugin filenames, event handling and malformed responses. They do not start QEMU.

The last command takes about a minute on the test host. Set `QEMU` if the executable is outside your PATH. The boot test requires `QEMU_ROM`. It snapshots the five SeaBIOS inputs from [the firmware study](Firmware.md) and uses the exact digests in [firmware.py](firmware.py). It stages the checked bytes for both the control and monitor. An absent or different firmware set returns status 2 before boot. A failure after preflight remains a failed test.

In [a different SeaBIOS build](https://github.com/KirtusJ/Emperor/issues/3), a changed page at E8400h fell outside the trace-backed set. Matching page sets between control and monitor cannot establish attribution for each changed address. The pinned run on QEMU 11.1.0 found 101 distinct upper addresses varying in the control and 117 in the monitor. Seventeen varied only in the monitor and one only in the control. This observation leaves their individual causes open. A new firmware profile requires its own attribution evidence. [QMP](https://www.qemu.org/docs/master/interop/qemu-qmp-ref.html) uses pipes. Firmware and timing differences may change which memory windows are active. Investigate a failure before applying any platform-specific expectation. Consult the [SeaBIOS boot path](https://github.com/coreboot/seabios/blob/rel-1.16.3/src/boot.c), [keyboard](https://fd.lod.bz/rbil/interrup/bios/1600.html) and [video](https://www.ctyme.com/intr/rb-0106.htm) conventions for context.
