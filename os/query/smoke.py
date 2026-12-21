"""Small static replay. Only run the locally built Rust tool, never the sector."""
from hashlib import sha256
from pathlib import Path
import subprocess
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent))
from receipt import require, sector

DIGEST = "1b6927f345fe3504de63edfd7f3b866982bbd1c0564bd23c4070d4d26f313a47"


def check(gate, sample, status, expected):
    p = subprocess.run([gate], input=sample, capture_output=True, timeout=5)
    require(p.returncode == status and not p.stderr and p.stdout.decode().splitlines() == [expected],
            (expected, p.returncode, p.stdout[:100]))


def main():
    require(len(sys.argv) in (2, 3), "trusted gate path and optional flat assembler output")
    gate = Path(sys.argv[1]).resolve(strict=True)
    orig = sector()
    body = bytes.fromhex((HERE/"hand.hex").read_text(encoding="ascii"))
    full = body.ljust(510, b"\0")+b"\x55\xaa"
    require(len(body) == 199 and sha256(full).hexdigest() == DIGEST, "unexpected query sector")
    if len(sys.argv) == 3:
        with Path(sys.argv[2]).open("rb") as f:
            require(f.read(513) == full, "flat assembly disagreement")
    check(gate, body, 0, "closed 235 248 16")
    for b in (orig[:183], body[:-1], body+b"\0", full):
        check(gate, b, 1, "outside Length")

    # Old site, instruction length and expected number of states. These ten
    # constants keep this check independent of the disassembler's enumeration.
    for pc, size, states in [(24, 3, 254), (35, 3, 254), (40, 3, 254), (53, 3, 254),
                             (90, 3, 0), (95, 3, 254), (114, 2, 235), (118, 2, 235),
                             (126, 2, 235), (155, 2, 235)]:
        q = pc + (16 if pc >= 100 else 0)
        require(orig[pc] == body[q], "changed opcode")
        trial = body[:q+1] + orig[pc+1:pc+size] + body[q+size:]
        require(trial != body, "unchanged field")
        if states:
            check(gate, trial, 0, f"closed {states} {states+13} 16")
        else:
            check(gate, trial, 1, "refused 189 Depth depth=5")
    print("sector identity, selected profile, length controls and ten closure decisions agree")


if __name__ == "__main__":
    main()
