"""Recover the four complete guest PNG files from one unmodified QEMU P6 capture."""
import argparse
from hashlib import sha256
from pathlib import Path
import zlib

HEADER = b"P6\n1920 1080\n255\n"
LIMIT = 1920 * 1080 * 3
ORDER = (("mascot", 512, 512), ("light", 1440, 360), ("dark", 1440, 360), ("icon", 64, 64))


def require(ok, why):
    if not ok:
        raise ValueError(why)


def packet(raw, brand, size, check):
    require(len(raw) == LIMIT + len(HEADER) and raw.startswith(HEADER), "P6 frame")
    require(10 < size <= LIMIT, "packet length")
    data = raw[len(HEADER):len(HEADER) + size]
    require(zlib.adler32(data) == check, "frame differs from serial checksum")
    require(data[:8] == b"PCPROO01" and data[8] == ("emperor", "splendida").index(brand)
            and data[9] == len(ORDER), "wrong application, brand or count")
    pos = 10
    images = {}
    for name, width, height in ORDER:
        end = pos + 4 + int.from_bytes(data[pos:pos + 4], "big")
        require(pos + 4 < end <= size, "extent")
        png = data[pos + 4:end]
        require(png[:16] == b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR", "PNG signature")
        require(png[16:24] == width.to_bytes(4, "big") + height.to_bytes(4, "big"),
                "unexpected dimensions")
        require(png[24:29] == b"\x08\x06\0\0\0", "expected RGBA8")
        i = 8
        for tag in (b"IHDR", b"sRGB", b"IDAT", b"IEND"):
            j = i + 8 + int.from_bytes(png[i:i + 4], "big")
            require(j + 4 <= len(png) and png[i + 4:i + 8] == tag, "PNG extent or tag")
            require(zlib.crc32(png[i + 4:j]) == int.from_bytes(png[j:j + 4], "big"),
                    "chunk checksum")
            if tag == b"IDAT":
                z = zlib.decompressobj()
                cap = (width * 4 + 1) * height
                samples = z.decompress(png[i + 8:j], cap + 1)
                require(z.eof and not z.unused_data and len(samples) == cap, "compressed extent")
                require(set(samples[::width * 4 + 1]) <= {0, 1, 2}, "unexpected filters")
            if tag == b"IEND":
                require(j == i + 8, "nonempty terminator")
            i = j + 4
        require(i == len(png), "trailing data")
        images[name + ".png"] = png
        pos = end
    require(pos == size, "trailing files")
    return images


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("brand", choices=["emperor", "splendida"])
    p.add_argument("ppm", type=Path)
    p.add_argument("length", type=int)
    p.add_argument("checksum", type=int)
    p.add_argument("destination", type=Path, help="a new directory")
    args = p.parse_args()
    with args.ppm.open("rb") as f:
        files = packet(f.read(LIMIT + len(HEADER) + 1), args.brand, args.length, args.checksum)
    args.destination.mkdir()
    for name in sorted(files):
        with (args.destination / name).open("xb") as f:
            f.write(files[name])
        print(sha256(files[name]).hexdigest(), name, sep="  ")


if __name__ == "__main__":
    main()
