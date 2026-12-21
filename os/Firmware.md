# What a blank monitor can mean

The [monitor](README.md) produced **no visible prompt while continuing to accept keys** in one virtual machine. At three successive checkpoints, the entire 256-byte page matched the expected changes. In another machine a visible boot menu was followed by no observed sector load. Treating both observations as a monitor failure would lose information.

These are compatibility observations for one reviewed sector in QEMU. They do not establish portability to arbitrary firmware. Both firmware families share this emulator, and [SeaBIOS release notes](https://github.com/coreboot/seabios/blob/master/docs/Releases.md) record code ported from Bochs.

## Controlled comparisons

The [test](firmware.py) fixes QEMU 11.1.0 TCG (package v11.1.0-12130-ge470268ff4), one virtual PC, 32 MiB, `qemu64,-apic`, ISA VGA and a read-only floppy. It supplies each video ROM at C0000h with QEMU's [generic loader](https://www.qemu.org/docs/master/system/generic-loader.html). Omitting the loader's CPU number leaves the starting PC alone. One medium is exactly 512 bytes. The other contains precisely that sector followed by zeroes up to 1,474,560 bytes. The two are different device inputs. First compare disk presentation within each firmware pair.

| System | Video | One sector | Full medium | Interrupt 10h on the full medium |
|---|---|---|---|---|
| SeaBIOS | LGPL VGA | Reached | Reached | C000:0152 |
| SeaBIOS | SeaVGABIOS | Reached | Reached | C000:5606 |
| Bochs BIOS | LGPL VGA | Disk read failure | Reached | C000:0152 |
| Bochs BIOS | SeaVGABIOS | Disk read failure | Reached | C000:55CE |

**Reached** requires sector equality at 7C00h, a prompt in VGA text memory, then six input groups with expected display, full page, sector and unchanged vectors. The display comparison ignores trailing whitespace. All six successful cases ended with the same page. Both disk failures showed the firmware's boot-disk read error and no matching sector at the observation point. Changing the medium changes what the virtual drive reports, including its geometry. These data do not isolate a particular firmware routine.

For the full medium and LGPL VGA, change just one factor at a time from the successful configurations.

| Change | SeaBIOS | Bochs BIOS |
|---|---|---|
| Use the default APIC configuration | Reached | Boot menu, no matching sector within 11 seconds |
| Omit the explicit video ROM load | Reached | Matching sector, no prompt, three page checks passed |

For that last case, the first five observed bytes at C0000h were zero. From an empty page, `FF:AA.` put AAh at FFh, `BB.` put BBh at 00h, then `FF:CC.` replaced AAh with CCh. A loaded sector alone would not establish input processing. The screen check refers only to the standard text buffer. A timeout does not prove nontermination.

An initial trial changed just the system BIOS in the original PCI VGA setup. No Bochs prompt appeared. An attempt to set a `romfile` device property directly on ISA VGA was rejected by this QEMU build. A legacy ROM reported a missing VGA image. These exploratory failures motivated the fixed loader and the separate controls above. No binary was modified to reach the prompt.

## Firmware stack samples

The [frame observer](invariant/Frames.md) checks the software interrupt frame before considering what the firmware does next. Under all four pairs on the full medium, `A/=` gave 16 expected handler entries, 15 observed returns and a final outstanding keyboard request. The lowest SP on handler entry was 7BF0h with SS zero, exactly 16 bytes below the starting value. Each run rejected nine damaged observations. The next columns concern subsequent firmware activity.

| System | Video | Lowest sampled SP while SS = 0 | Distance below 7C00h | Other SS values sampled |
|---|---|---|---:|---|
| SeaBIOS | LGPL VGA | 7BD4h | 44 B | D900h |
| SeaBIOS | SeaVGABIOS | 7BEAh | 22 B | D900h, E83Ah |
| Bochs BIOS | LGPL VGA | 7BD4h | 44 B | None observed |
| Bochs BIOS | SeaVGABIOS | 7BA8h | 88 B | None observed |

The original diagnostic additionally required a stack-segment switch. That observation was specific to its SeaBIOS configuration. Both Bochs trials failed that additional requirement despite the correct entry frames. The original check is retained in its own test. The comparative run uses the same frame and return tests and records segment switches separately. It sampled 256 later dispatch points per pair. These are observed offsets, not maximum stack requirements. SP values in other segments cannot be compared as offsets into the same stack.

## Reproduce

Use a trusted local QEMU installation and the [original sector](pbos.bin). No guest networking or writable disk is used. Obtain the ROMs from signed package indexes. The script reads only the named files and checks the exact digests before staging, but a digest distributed with the test cannot authenticate the test itself.

* Set `QEMU` to the executable and `QEMU_ROM` to the directory containing the listed SeaBIOS files, including the two Linux boot support images and kvmvapic.bin. The tested files came from [seabios 1.16.3-2](https://packages.debian.org/trixie/seabios).
* Put `BIOS-bochs-latest` from [bochsbios 3.0+dfsg-1](https://packages.debian.org/trixie/bochsbios) and `vgabios.bin` from [vgabios 0.8a+ds-2](https://packages.debian.org/trixie/vgabios) together in a separate directory. The tested archive used Debian trixie, 21 November 2026. Local verification initially failed because the key reader rejected absolute Windows paths. Verification succeeded with the same keys under relative paths, before the package files were used.
* From the repository root run the following with Python 3. Use only a locally built, inspected [observer](invariant/frames.rs) for the optional final command. It runs as native code in the host emulator. The final command also repeats the original diagnostic.

```sh
python -BSO os/firmware.py path/to/other-roms
python -BSO os/firmware.py path/to/other-roms --controls
python -IBSO os/invariant/frames_test.py path/to/frames.dll path/to/other-roms
```

Different timeouts, media, devices and versions can change the observations. The first two scripts compare with the recorded categories so a difference is reported explicitly.
