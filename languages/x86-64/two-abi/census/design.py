"""The complete two-convention design. No compiler or checker imports."""
from collections import Counter
from dataclasses import dataclass
from itertools import combinations, product
from pathlib import Path
import sys

TOOLCHAINS = (
    ("clang", "x86_64-pc-windows-gnu", "win64"),
    ("clang", "x86_64-unknown-linux-gnu", "sysv"),
    ("rustc", "x86_64-pc-windows-gnu", "win64"),
    ("rustc", "x86_64-unknown-none", "sysv"),
)
LEVELS = ("0", "1", "2", "3", "s", "z")
CONSTANTS = (0, 1, 10, 127, 128, 4064, 2147483647, 2147483648, 4294967295)
MAX = (1 << 32) - 1


@dataclass(frozen=True)
class Cell:
    name: str
    tool: str
    target: str
    abi: str
    level: str
    kind: str
    constant: int

    @property
    def limit(self):
        if self.kind == "signed":
            return None
        return self.constant - int(self.kind == "lt")

    @property
    def group(self):
        if self.limit is None:
            return "signed"
        if self.limit in (-1, MAX):
            return "constant"
        if self.limit == 0:
            return "zero"
        return "other"

    def source(self):
        op = "<" if self.kind == "lt" else "<="
        signed = self.kind == "signed"
        if self.tool == "clang":
            arg = "int" if signed else "unsigned int"
            suffix = "" if signed else "u"
            return (f"unsigned int f({arg} x) {{ "
                    f"return x {op} {self.constant}{suffix}; }}\n")
        arg = "i32" if signed else "u32"
        return ("#![no_std]\n#[no_mangle]\n"
                f'pub extern "C" fn f(x: {arg}) -> u32 {{ '
                f"(x {op} {self.constant}{arg}) as u32 }}\n")

    def args(self):
        if self.tool == "clang":
            return [f"--target={self.target}", f"-O{self.level}", "-c", "f.c", "-o", "f.o"]
        return ["--edition=2021", "--crate-type=lib", "--target", self.target,
                "-C", f"opt-level={self.level}", "--emit=obj", "f.rs", "-o", "f.o"]


def cells():
    rows = []
    for toolchain, level, kind, c in product(TOOLCHAINS, LEVELS, ("lt", "le"), CONSTANTS):
        rows.append(Cell(f"U{len(rows)+1:03}", *toolchain, level, kind, c))
    for i, (toolchain, level) in enumerate(product(TOOLCHAINS, LEVELS), 1):
        rows.append(Cell(f"S{i:03}", *toolchain, level, "signed", 10))
    if Counter(x.group for x in rows) != {"signed": 24, "constant": 48, "zero": 48, "other": 336}:
        raise ValueError("cell denominator")
    return rows


def pairs(rows):
    for a, b in combinations([x for x in rows if x.limit is not None and x.limit >= 0], 2):
        if a.abi != b.abi:
            continue
        d = abs(a.limit - b.limit)
        if d <= 1:
            yield a, b, d


def manifest():
    rows = cells()
    counts = Counter((x.abi, d) for x, _, d in pairs(rows))
    want = {(abi, d): 1554 if d == 0 else 1872 for abi, d in product(("sysv", "win64"), (0, 1))}
    if counts != want:
        raise ValueError(counts)
    records = ["cell\ttool\ttarget\tabi\tlevel\tkind\tconstant\tinclusive\tgroup"]
    for row in rows:
        bound = "-" if row.limit is None else str(row.limit)
        records.append("\t".join((row.name, row.tool, row.target, row.abi, row.level, row.kind,
                                  str(row.constant), bound, row.group)))
    return ("\n".join(records) + "\n").encode("ascii")


def confirm():
    if manifest() != Path(__file__).with_name("cells.tsv").read_bytes():
        raise ValueError("design does not match the independent record")


if __name__ == "__main__":
    if sys.argv[1:] == ["--emit"]:
        sys.stdout.buffer.write(manifest())
    elif len(sys.argv) == 1:
        confirm()
        print("unsigned=432 signed=24 equal=3108 adjacent=3744")
    else:
        raise SystemExit("usage: design.py [--emit]")
