"""Compare Lean's literal data with the fixed sector and the Rust search list.

This script neither generates proof code nor executes code from a witness.
Use a reviewed copy of the two Lean source files.
"""
from pathlib import Path
import hashlib
import re
import sys

ROOT = Path(__file__).resolve().parent
ID = "d7b866bc849aa2e49a5675709ee80d50074d17cebb2eaff04493acfcee8a864b"


def require(ok, why):
    if not ok:
        raise ValueError(why)


def lines(seq, count):
    return ",\n".join("  " + ", ".join(seq[i:i+count]) for i in range(0, len(seq), count))


def compare(sector, details, literal):
    require(len(sector) == 512 and hashlib.sha256(sector).hexdigest() == ID, "sector identity")
    require(sector[183:] == bytes(327) + b"\x55\xaa", "suffix")
    image = lines([f"0x{x:02x}" for x in sector[:183]], 12)
    states = []
    for row in details.splitlines():
        if row.startswith("state "):
            require(re.fullmatch(r"state \d{1,3} [012] [012] \d{1,13}", row), "state row")
            fields = list(map(int, row.split()[1:]))
            require(fields[0] < 183 and fields[3] < 256**5, "field")
            states.append("⟨" + ", ".join(map(str, fields)) + "⟩")
    require(len(set(states)) == len(states) == 178, "state count")
    data = ("def image : List Nat := [\n" + image + "]\n\n"
            "def candidate : List State := [\n" + lines(states, 3) + "]\n\nend Monitor\n")
    require(literal.count("def image :") == 1 and literal.endswith(data), "literal comparison")


def main(details):
    raw = (ROOT.parent / "pbos.bin").read_bytes()
    witness = details.read_text(encoding="ascii")
    literal = (ROOT / "Instance.lean").read_text(encoding="utf8")
    compare(raw, witness, literal)
    for args in [
        (bytes([raw[0] ^ 1]) + raw[1:], witness, literal),
        (raw, witness.replace("state 10 0 1 0", "state 11 0 1 0"), literal),
        (raw, witness, literal.replace("0x31,", "0x30,", 1)),
    ]:
        try:
            compare(*args)
        except ValueError:
            continue
        raise ValueError("a changed input was accepted")
    print("183 code bytes, 329 suffix bytes and 178 states agree; three adverse controls rejected")


if __name__ == "__main__":
    if len(sys.argv) != 2:
        raise SystemExit("usage: python bind.py STATES")
    main(Path(sys.argv[1]))
