"""Separate fixed gate regression and concrete-path observations.

Pass the path of the locally built, trusted gate executable. Test images are
stdin data only. No executable code is loaded from an image.
"""
from pathlib import Path
import subprocess
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from trials import Machine, fixed, passed, require, stale_fields
from layout import LIVE, sector
from invariant.trace_steps import Observe, graph


def call(executable, body):
    result = subprocess.run([executable, "--graph"], input=body,
                            stderr=subprocess.PIPE, stdout=subprocess.PIPE, timeout=10)
    require(not result.stderr and result.returncode in (0, 1), "tool failure or no verdict")
    lines = result.stdout.decode("ascii").splitlines()
    require(lines, "empty result")
    if result.returncode:
        require(len(lines) == 1 and lines[0].startswith(("outside ", "refused ")), "refusal")
    else:
        require(lines[-1].startswith("closed ") and all(
            l.startswith(("state ", "edge ")) for l in lines[:-1]), "unrecognized graph")
    return lines


def check_edges(image, lines):
    require(lines[-1] == "closed 235 248 16", "successor relation changed")
    nodes, out = graph("\n".join(lines[:-1]), live=LIVE, expected=(235, 248))
    require(len({pc for pc, *_ in nodes}) == 91, "site count")
    keys = bytes(range(256)) + b"FF:AA.BB.00:/?=FF:" + b"."*256 + b"/"*256 + b"="
    for cs in (0, 0x7c0):
        watch = Observe(nodes, out, cs, live=LIVE)
        m = Machine(image, cs, 0xa5, observe=watch)
        result = m.run(keys)
        require(passed(result) and nodes[watch.previous][0] == 29, ("trace", result))
        print(f"CS {cs:04x}", sum(watch.visits.values()), "steps", len(watch.visits),
              "states", len(watch.links), "edges")
        require(len(watch.visits) == len(nodes) and len(watch.links) == 248, "coverage")


def main(gate):
    clean = fixed()
    for sample in (b"", sector()[:183], clean[:LIVE-1], clean[:LIVE+1], clean):
        require(call(gate, sample) == ["outside Length"], "profile boundary")
    check_edges(clean, call(gate, clean[:LIVE]))
    require(clean[43:45] == bytes.fromhex("eb ee"), "silent jump")
    # The bytes for the arithmetic in Detour.lean use decimal site numbers.
    links = {130: "7297a7", 134: "7793a3", 142: "eb8b9b"}
    seen = set()
    for label, (image, (old, pc, dst, land)) in sorted(stale_fields().items()):
        report = call(gate, image[:LIVE])[-1]
        print(label, old, report)
        if pc in links:
            require((dst, land) == (27, 43)
                    and (clean[pc:pc+2]+image[pc+1:pc+2]).hex() == links[pc],
                    "detour arithmetic")
            seen.add(pc)
        if old == 90:
            require(report == "refused 189 Depth depth=5", "stack comparison")
        else:
            wanted = "closed 235 248 16" if (pc in links or old == 155) else "closed 254 267 16"
            require(report == wanted, "changed gate result")
    require(seen == set(links), "missing detour")


if __name__ == "__main__":
    require(len(sys.argv) == 2, "path to the trusted, locally built gate")
    main(Path(sys.argv[1]).resolve(strict=True))
