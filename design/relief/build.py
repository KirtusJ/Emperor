"""Build the two native PCP-OS guests. No host rasterizer is used."""
import argparse
from hashlib import sha256
from pathlib import Path
import subprocess

HERE = Path(__file__).resolve().parent
FONT = "4b38d82140e15d98401f4479d3fb6fc99fc6f44444a57c987f5c8fe2ad6f0b16"
FLAGS = [
    "--target", "x86_64-unknown-none", "--edition=2021",
    "-Cpanic=abort", "-Crelocation-model=static", "-Ccode-model=large",
    "-Copt-level=3", "-Ccodegen-units=1", "-Coverflow-checks=yes",
]


def require(ok, subject):
    if not ok:
        raise ValueError(subject)


def points(path):
    """Copy the unscaled points of the wordmarks to the build."""
    from fontTools.ttLib import TTFont
    require(sha256(path.read_bytes()).hexdigest() == FONT, "expected Libre Bodoni Regular")
    with TTFont(path, recalcTimestamp=False) as font:
        require(font["head"].unitsPerEm == 1000, "font units")
        cmap = font.getBestCmap()
        yield "pub fn letter(b:u8)->(i32,&'static [&'static [(i16,i16,bool)]]){match b {\n"
        for char in sorted(set("EmperorSplendida")):
            name = cmap[ord(char)]
            glyph = font["glyf"][name]
            require(not glyph.isComposite(), name)
            xy, ends, flags = glyph.getCoordinates(font["glyf"])
            yield "b'%s'=>(%s,&[" % (char, font["hmtx"][name][0])
            i = 0
            for end in ends:
                yield "&["
                while i <= end:
                    yield "(%s,%s,%s)," % (*xy[i], str(bool(flags[i] & 1)).lower())
                    i += 1
                yield "],"
            yield "]),\n"
        yield "_=>panic!()}}\n"


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("pcp", type=Path, help="pinned PCP-OS checkout")
    parser.add_argument("font", type=Path, help="LibreBodoni-Regular.ttf")
    parser.add_argument("--rustc", default="rustc", help="compiler command or absolute path")
    args = parser.parse_args()
    store = args.pcp.resolve() / "store"
    common = store / "native/guest"
    relief = store / "engines/relief"
    out = HERE / "build"
    out.mkdir(exist_ok=True)
    require(not out.is_symlink(), "unexpected link")
    (out / "letters.rs").write_bytes("".join(points(args.font)).encode("ascii"))

    def rust(*opts):
        subprocess.run([args.rustc, *FLAGS, *opts], check=True, cwd=HERE)

    for name, crate in (("pcp_game_guest", common), ("relief", relief)):
        rust("--crate-name", name, "--crate-type", "rlib", crate / "src/lib.rs",
             "-o", "build/lib" + name + ".rlib")
    for brand in ("emperor", "splendida"):
        result = "build/" + brand + ".elf"
        rust("--crate-name", "emblems", "-Cstrip=symbols", "-Dwarnings",
             "-Clink-arg=-z", "-Clink-arg=max-page-size=4096",
             "-Clink-arg=--build-id=none", "-Clink-arg=-T" + str(relief / "guest.ld"),
             "--extern", "pcp_game_guest=build/libpcp_game_guest.rlib",
             "--extern", "relief=build/librelief.rlib",
             "--cfg", brand, "src/main.rs", "-o", result)
        print(sha256((HERE / result).read_bytes()).hexdigest(), result)


if __name__ == "__main__":
    main()
