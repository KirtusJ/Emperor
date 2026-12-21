"""Check sampled instruction paths against the actual graph reported by audit.rs."""
from collections import Counter
from pathlib import Path
import re
import sys

from unicorn.x86_const import (UC_X86_REG_AX, UC_X86_REG_BX, UC_X86_REG_CS, UC_X86_REG_DS,
                               UC_X86_REG_SS, UC_X86_REG_SP)

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from emulate import BASE, exercise
from receipt import require, sector


def graph(details, *, live=183, expected=(178, 190)):
    nodes, edges = [], set()
    for line in details.splitlines():
        if line.startswith("state "):
            require(re.fullmatch(r"state \d{1,3} [012] [012] \d{1,13}", line), "bad node")
            pc, bx, ah, tag = map(int, line.split()[1:])
            require(10 <= pc < live and tag < 256**5, "invalid node fields")
            nodes.append((pc, bx, ah, tag))
        if line.startswith("edge "):
            require(re.fullmatch(r"edge \d{1,3} \d{1,3}", line), "bad edge")
            _, a, b = line.split()
            pair = (int(a), int(b))
            require(pair not in edges, "duplicate reported edge")
            edges.add(pair)
    require(len(set(nodes)) == len(nodes) == expected[0] and len(edges) == expected[1], "graph size")
    require(nodes[0] == (10, 0, 1, 0), "start")
    out = [[] for _ in nodes]
    for a, b in sorted(edges):
        require(a < len(nodes) and b < len(nodes), "invalid edge")
        out[a].append(b)
    require(all(len(v) in (1, 2) for v in out), "outdegree")
    return nodes, out


class Observe:
    def __init__(self, nodes, out, cs, *, live=183):
        self.live = live
        self.nodes, self.out, self.cs = nodes, out, cs
        self.previous = None
        self.visits, self.links = Counter(), Counter()
        self.preamble = iter((0, 2, 4, 6, 9))

    def __call__(self, cpu, address, size, user):
        pc = address - BASE
        if self.previous is None:
            want = next(self.preamble, None)
            if want is not None:
                require(pc == want, "unexpected startup")
                return
            options = [0]
        else:
            options = [i for i in self.out[self.previous] if self.nodes[i][0] == pc]
        require(len(options) == 1, f"missing or ambiguous edge to {pc:x}")
        idx = options[0]
        site, bx, ah, tags = self.nodes[idx]
        reg = cpu.reg_read
        require(pc == site and reg(UC_X86_REG_CS) == self.cs, "wrong offset or CS")
        require(reg(UC_X86_REG_DS) == reg(UC_X86_REG_SS) == 0, "segment base")
        if bx:
            v = reg(UC_X86_REG_BX)
            require((v >> 8 == 0x7e) if bx == 1 else (v == 7), "BX fact")
        if ah:
            require(reg(UC_X86_REG_AX) >> 8 == (0 if ah == 1 else 14), "AH fact")
        sp = reg(UC_X86_REG_SP)
        require(BASE-sp == 2*((tags.bit_length()+7)//8), "stack depth")
        while tags:
            tags, word = divmod(tags, 256)
            # Tag 1 is data. The abstract model does not specify its value.
            if word != 1:
                ret = int.from_bytes(cpu.mem_read(sp, 2), "little")
                require(10 <= word < self.live and ret + 16*self.cs == BASE+word, "return word")
            sp += 2
        self.visits[idx] += 1
        if self.previous is not None:
            self.links[self.previous, idx] += 1
        self.previous = idx


def controls(image, nodes, out):
    def wrong(pc, field, value):
        return [tuple(value if s[0] == pc and i == field else x for i, x in enumerate(s))
                for s in nodes]

    # Change only the reported relation or facts. The executed bytes never change.
    for states, links, reason in (
        (nodes, [[]] + out[1:], "missing or ambiguous edge to d"),
        (wrong(13, 1, 2), out, "BX fact"),
        (wrong(29, 2, 2), out, "AH fact"),
        (wrong(13, 3, 1), out, "stack depth"),
        (wrong(0xb3, 3, 0x1c01), out, "return word"),
    ):
        try:
            exercise(image, b"", observe=Observe(states, links, 0))
        except ValueError as err:
            require(str(err) == reason, str(err))
            continue
        raise RuntimeError("accepted observation control " + reason)
    print("rejected five altered descriptions during execution of unchanged bytes")


def main(path):
    nodes, out = graph(path.read_text(encoding="ascii"))
    image = sector()
    keys = bytes(range(256)) + b"FF:AA.BB.00:/=FF:" + b"."*256 + b"/"*256 + b"="
    for cs in (0, 0x7c0):
        watch = Observe(nodes, out, cs)
        exercise(image, keys, cs, watch)
        require(watch.previous is not None and nodes[watch.previous][0] == 0x1d, "last wait")
        print("CS", hex(cs), "post-entry dispatches", sum(watch.visits.values()),
              "distinct nodes", len(watch.visits), "distinct edges", len(watch.links))
        require(len(watch.visits) == len(nodes) and len(watch.links) == 190, "coverage")
    controls(image, nodes, out)


if __name__ == "__main__":
    require(len(sys.argv) == 2, "supply audit --details output")
    main(Path(sys.argv[1]))
