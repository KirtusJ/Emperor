# Rendering the two project emblems

This workshop draws the original birds. For the crowned Emperor artwork, see the [publication step](../README.md).

This optional workshop contains the artwork source for [Emperor Lang](../README.md) and Scarlett, the mascot of [Splendida](https://github.com/KirtusJ/Splendida). It is separate from the language, the proof assistant and their build dependencies.

## Image formation

1. The [bird contours](src/birds.rs) describe enamel regions with cubic edges. The [scan converter](src/scan.rs) evaluates the paths in the guest with 4 × 4 coverage samples. The font input supplies unscaled quadratic contours.
2. The [native application](src/main.rs) computes the distance to each edge and a rounded height for that plate. [PCP-OS Relief 0.1.0](https://github.com/KirtusJ/pcp-os/tree/181b7fce1d4117778918cec441925fda9271fabf/store/engines/relief) illuminates a 512 × 512 mesh. The application filters the resulting light within each material, applies the pigments and integrates the covered area when reducing the image. These heights are a design choice with no physical units.
3. The same guest composes the two backgrounds and lettering. Its [PNG encoder](src/packet.rs) emits four RGBA8 images. The display carries the encoded bytes. A screen capture of that display is a transport frame, not a picture to publish.

## Inputs and build

Use a clean checkout of [PCP-OS at 181b7fce](https://github.com/KirtusJ/pcp-os/tree/181b7fce1d4117778918cec441925fda9271fabf) with its [native guest library](https://github.com/KirtusJ/pcp-os/tree/181b7fce1d4117778918cec441925fda9271fabf/store/native/guest). Obtain [LibreBodoni-Regular.ttf](https://github.com/KirtusJ/scarlett/blob/af51f0b050501fa47e229d88adc861c35d2f6f41/design-system/modules/type/LibreBodoni-Regular.ttf) from the linked revision. The [SIL Open Font License](https://github.com/KirtusJ/scarlett/blob/af51f0b050501fa47e229d88adc861c35d2f6f41/design-system/modules/type/OFL.txt) applies to the font. Keep the font and generated glyph data outside the published assets.

The build used rustc 1.100.1 with the `x86_64-unknown-none` target, Python 3.14 and fontTools 4.69.1. With these installed, run from the repository root using the two paths as arguments.

```sh
python3 -BO design/relief/build.py /path/to/pcp-os /path/to/LibreBodoni-Regular.ttf
```

[build.py](build.py) checks the font digest, copies original outline points and builds `emperor.elf` and `splendida.elf` in its own `build` directory. The compiler accepted the upstream guest library with two warnings about the pointer signatures of `memset` and `memcpy`. The application build used warnings as errors. The ELF files are guest applications. Loading one as a host executable is unsupported.

## Single entry

The [entry guard](src/entry_guard.rs) admits one renderer per loaded guest image. An unexpected second call exits with status 7 before borrowing any of the eight work arrays. The claim never resets. To test just the guard from the repository root, use a temporary host executable.

```sh
work=$(mktemp -d)
rustc --edition=2021 -Dwarnings --test design/relief/src/entry_guard.rs -o "$work/entry-guard"
"$work/entry-guard"
```

The host test checks two competing claims and a later refusal. It runs no rendering code. The recorded captures below predate the guard.

## Capturing the guest files

The following step requires an existing PCP-OS native-application guest with a 1920 × 1080 display and serial logging. This repository does not ship a VM image. The observed setup was a disposable QEMU Q35 guest with software emulation, UEFI, 640 MiB of RAM, networking off and a temporary copy of the boot disk. Load one ELF per boot as a native program through the PCP-OS launcher. Confirm the reported application digest against the file you built.

After the serial line `RELIEF PNG length CHECK checksum`, save a lossless raw QEMU `screendump` in binary PPM format. Do so before pressing a key. The application waits up to 45 guest seconds. A key completes the run with status zero. A timeout is a failed capture. The packed frame uses the first `length` RGB bytes in row order. These values are decimal. Use the actual serial values, not values inferred from an image.

For example, with the two observed frames and fresh output directories, run the following commands.

```sh
python3 -IBSO design/relief/unpack.py emperor emperor.ppm 369152 760926065 emperor-png
python3 -IBSO design/relief/unpack.py splendida splendida.ppm 430143 4170119046 splendida-png
(cd emperor-png && sha256sum --check --strict ../design/SHA256SUMS)
```

[unpack.py](unpack.py) verifies the frame length, Adler-32, brand, file extents, chunk checksums and bounded compressed streams. It copies the guest files byte for byte to a new directory. It performs no rasterization. The two sets of four SHA-256 values are recorded in the corresponding project's `design/SHA256SUMS`. On the measured guest, fresh builds and boots reproduced the same PNG bytes. Compiler paths can change the ELF digest. An image digest checks file identity, not the origin of an arbitrary frame.

| Guest | Bytes in packet | SHA-256 of packet |
|---|---:|---|
| Emperor | 369,152 | `a98c775521464c20e89bb9e666e6d213f1062c39a119b7399db77c90f8037b12` |
| Splendida | 430,143 | `a39dc220413d381230290664e730c54697a282658816645b62684a6fdee22d3e` |

The guest reported 71 passing boot checks and a normal program exit for each recorded capture. On exit the free frame count returned to its starting value in both runs.
