"""Bounded paired key experiments on fixed local images in a 16-bit emulator.

No structural-relation result, disassembly or expected file bytes are used to
decide whether the observed behavior matches the key table.
"""
from collections import Counter, namedtuple
from functools import lru_cache
import argparse
import csv
import hashlib
import sys
from pathlib import Path

import unicorn as uc
from unicorn.x86_const import (UC_X86_REG_AX as AX, UC_X86_REG_BX as BX, UC_X86_REG_CX as CX,
    UC_X86_REG_CS as CS, UC_X86_REG_DI as DI, UC_X86_REG_DS as DS, UC_X86_REG_DX as DX,
    UC_X86_REG_SI as SI, UC_X86_REG_SP as SP, UC_X86_REG_SS as SS, UC_X86_REG_EFLAGS as FLAGS)

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent))
sys.path.insert(0, str(HERE))
from model import Model
from oracle import Oracle
from receipt import require, sector
from layout import fixed, stale_fields

BASE, PAGE = 0x7c00, 0x7e00
STREAMS = [
    b"?", b"???", b"0123456789ABCDEF?", b"A5:3C???", b"aAbBcCdDeEfFgG?",
    b"9:;@AFGZ[az~?", b"\x00\x08\x09\x0a\x0d\x1b\x1f\x20\x7e\x7f\x80\xff?",
    b":/?/=??", b"12:AB.?=?12:/?", b"FE:12.34.56.?=FE:/?/?/?=",
    b"FF:7.?/??=", b"01:FF.00:01.=?00:/?/?=", b"A5:3C.?=?\r?",
    b"00:FF" + b"."*256 + b"?=00.?=", b"80:01.02.03.80:/?/?/?=",
    b"F:0:1:2:3:4:5:6:7:8:9:A:B:C:D:E:F:?",
    b"?0?F?A?:?.?/?=?\r?", b"A5:3C" + b"?"*256 + b".?=",
    *(b"A5:3C" + bytes([k]) + b"?" for k in range(256)),
    b"12:34.", b"12:34?."
]
WRAP = b">FE:12.34.56.?0156 =009C FE:/12 ?FFFE /34 ?00FE /56 ?01FE =009C "

Frame = namedtuple("Frame", "output page dx")
Trial = namedtuple("Trial", "status seen first_output first_page first_state")


@lru_cache(None)
def expected(stream):
    m, other = Model(), Oracle()
    result = []
    for key in (None, *stream):
        if key is not None:
            m.key(key)
            other.key(key)
            if key == 63:
                m.text += f"{m.i:02X}{m.v:02X} "
                other.text += bytes([other.i, other.v]).hex().upper()+" "
        require((m.text, m.page, m.i, m.v) == (other.text, other.page, other.i, other.v),
                "key table disagreement")
        result.append(Frame(m.text.encode("ascii"), bytes(m.page), (m.i << 8) | m.v))
        m.text = other.text = ""
    return tuple(result)


def cases():
    require(len(STREAMS) == 276 and len(set(STREAMS[18:274])) == 256, "unexpanded suite")
    require(b"".join(x.output for x in expected(STREAMS[9])) == WRAP, "wrap fixture")
    full = expected(STREAMS[13])
    require(full[261] == Frame(b".", b"\xff"*256, 0xff), "fill")
    require(full[263].output == b"=FF00 ", "maximum sum")
    require(full[-1] == Frame(b"=FE01 ", b"\0"+b"\xff"*255, 0x100), "overwrite")
    require(expected(STREAMS[-1])[-1] == expected(STREAMS[-2])[-1], "paired write")
    for i, stream in enumerate(STREAMS):
        name = f"key-{i-18:02x}" if 18 <= i < 274 else f"T{(i+1 if i < 18 else i-255):02}"
        yield name, stream, stream.replace(b"?", b"")


class Machine:
    """One immutable image per instance. Reset CPU state and writable RAM per trial."""
    def __init__(self, image, alias, fill, observe=None):
        c = self.cpu = uc.Uc(uc.UC_ARCH_X86, uc.UC_MODE_16)
        c.mem_map(0, 0x10000)
        self.image = image
        self.pattern = bytes([fill])*0x10000
        c.mem_write(0, self.pattern)
        c.mem_write(BASE, image)
        for reg, value in [(CS, alias), (DS, 0x123), (SS, 0x321), (SP, 0x8181),
                           (DX, 0xdead), (FLAGS, 0x403), (AX, 0x6abc)]:
            c.reg_write(reg, value)
        self.initial = c.context_save()
        c.hook_add(uc.UC_HOOK_MEM_WRITE, self.memory)
        c.hook_add(uc.UC_HOOK_INTR, self.service)
        if observe is not None:
            c.hook_add(uc.UC_HOOK_CODE, observe)

    def stop(self, status):
        self.status = status
        self.cpu.emu_stop()

    def memory(self, cpu, access, address, size, value, user):
        if size == 1 and PAGE <= address < PAGE+256:
            self.stores += 1
        elif size == 2 and BASE-10 <= address <= BASE-2 and not address % 2:
            self.depth = max(self.depth, BASE-address)
        else:
            # This population has a single expected guard site. Report any
            # other out-of-scope access as an unclassified failure.
            require(address == BASE-12 and size == 2, "unexpected guard address")
            self.stop("write-outside")

    def service(self, cpu, number, user):
        reg, put = cpu.reg_read, cpu.reg_write
        ax = reg(AX)
        if reg(SS) or reg(DS):
            return self.stop("segment")
        if number == 0x10:
            value = ax & 255
            if ax >> 8 != 14 or reg(BX) != 7 or not (value in (10, 13) or 32 <= value <= 126):
                return self.stop("video")
            self.text.append(value)
            if self.capture:
                self.events.append((self.seen, value, reg(DX)))
            put(AX, 0xfefe)
        elif number == 0x16 and ax >> 8 == 0:
            if reg(SP) != BASE:
                return self.stop("stack")
            if self.seen >= len(self.frames):
                return self.stop("extra-wait")
            f = self.frames[self.seen]
            observed = Frame(self.text, cpu.mem_read(PAGE, 256), reg(DX))
            for i, (a, b) in enumerate(zip(observed, f)):
                if a != b and self.first[i] == -1:
                    self.first[i] = self.seen
            self.text.clear()
            self.seen += 1
            if self.seen == len(self.frames):
                return self.stop("complete")
            put(AX, (self.seen % 256)*256 + self.keys[self.seen-1])
        else:
            return self.stop("service")
        for r in (BX, CX, DI, SI):
            put(r, 0xdead)

    def run(self, stream, *, capture=False, quota=None):
        c = self.cpu
        c.context_restore(self.initial)
        c.mem_write(BASE-12, self.pattern[BASE-12:BASE])
        c.mem_write(PAGE, self.pattern[PAGE:PAGE+256])
        self.frames = expected(stream)
        self.keys = stream
        self.events, self.capture = [], capture
        self.text = bytearray()
        self.first = [-1]*3
        self.seen = self.stores = self.depth = 0
        self.status = "no-return"
        if quota is None:
            quota = 3000 + 160*len(stream) + 2000*stream.count(b"=")
        try:
            c.emu_start(BASE, 65536, timeout=5_000_000, count=quota)
        except uc.UcError as e:
            self.status = f"engine-{e.errno}"
        if c.query(uc.UC_QUERY_TIMEOUT):
            self.status = "timeout"
        if self.status == "complete":
            require(self.seen == len(stream)+1, "incomplete pass")
            if self.stores != 256 + stream.count(b"."):
                self.status = "write-count"
        require(c.mem_read(BASE, 512) == self.image, "image change")
        return Trial(self.status, self.seen, *self.first)


def passed(t):
    return t.status == "complete" and max(t[2:]) < 0


def checks():
    m = Machine(fixed(), 0, 0xa5)
    # Surface output alone cannot decide whether the index moved before
    # printing. Observe DX on entry to the stub for each character.
    for keys, echo, data in [(b"12:A5.12:/", 0x1212, 0x1312), (b"FF:/", 0xffff, 0x00ff)]:
        require(passed(m.run(keys, capture=True)), "slash execution")
        last = [(c, dx) for n, c, dx in m.events if n == len(keys)]
        require(len(last) == 4 and last[0] == (47, echo)
                and all(dx == data for c, dx in last[1:]), "slash order")
    partial = m.run(b"?", quota=850)
    require(not passed(partial) and 0 < partial.seen < 2 and partial.status == "no-return",
            ("missing final wait", partial))
    require(passed(m.run(b"?")), "reset after truncation")
    # Alter only the observation, never a byte of the image.
    real = expected(b"12:34?")
    f = real[-1]
    require(f.dx == 0x1234 and f.output == b"?1234 ", "nondegenerate query")
    for bad, want in [(f._replace(dx=0x1334), (False, False, True)),
                      (f._replace(page=bytes([1])*256), (False, True, False)),
                      (f._replace(output=b"?3412 "), (True, False, False))]:
        class Drift(Machine):
            def service(self, cpu, number, user):
                if self.seen == len(real)-1 and number == 0x16:
                    self.frames = self.frames[:-1]+(bad,)
                super().service(cpu, number, user)
        result = Drift(fixed(), 0, 0).run(b"12:34?")
        require(result.status == "complete" and tuple(i == 6 for i in result[2:]) == want
                and not passed(result), "missed observation control")
    print("slash order, premature return, reset and three observation controls checked")


def attribution(keys, trial, twin):
    if passed(trial):
        return "passes" if passed(twin) else "control-only"
    if b"?" not in keys:
        return "no-query"
    before = keys.index(b"?")
    if trial.seen <= before or any(0 <= t <= before for t in trial[2:]):
        return "prefix"
    if not passed(twin):
        return "confounded"
    # Delivered at least the first query, matching prefix, clean paired control.
    # A later difference can also be an interaction with subsequent keys.
    return "after-query"


def report(name, image, dest, receipt, baseline=False):
    digest = hashlib.sha256()
    tally, status, locality = Counter(), Counter(), Counter()
    scheduled = observed = peak = 0
    first = None
    for cs in (0, 0x7c0):
        for fill in (0, 0xa5):
            m = Machine(image, cs, fill)
            for case, stream, control in cases():
                stripped = m.run(control)
                peak = max(peak, m.depth)
                ordered = [("control", control, stripped)]
                if not baseline:
                    actual = m.run(stream)
                    peak = max(peak, m.depth)
                    ordered.append(("full", stream, actual))
                    locality[attribution(stream, actual, stripped)] += 1
                for side, keys, t in ordered:
                    scheduled += len(keys)+1
                    observed += t.seen
                    status[t.status] += 1
                    tally[side, "runs"] += 1
                    tally[side, "fails"] += int(not passed(t))
                    tally[side, "text"] += int(t.first_output >= 0)
                    tally[side, "page"] += int(t.first_page >= 0)
                    tally[side, "state"] += int(t.first_state >= 0)
                    if first is None and not passed(t):
                        first = (case, side, *t)
                    row = [name, cs, fill, case, side, len(keys)+1, *t]
                    line = ("\t".join(map(str, row))+"\n").encode("ascii")
                    digest.update(line)
                    if dest is not None:
                        dest.write(line)
    print(name, f"{observed}/{scheduled} waits", dict(status), "stack", peak,
          "sha256", digest.hexdigest(), flush=True)
    for side in ("control", "full"):
        if tally[side, "runs"]:
            require(tally[side, "runs"] == 1104, "run count")
            print(" ", side, *(f"{k}={tally[side,k]}" for k in ("runs","fails","text","page","state")))
    if first is not None:
        print(" ", dict(locality), "first", first)
    if name in ("original", "successor"):
        require(first is None and scheduled == observed, "clean image failed")
    # Receipts lock the whole sequence of rows, including interruptions.
    # An identical negative outcome is a reproducible rejection, never a pass.
    require(receipt.pop(name) == [str(observed), str(scheduled), digest.hexdigest()],
            "observations differ from the recorded trial")
    require(set(status) <= {"complete", "write-count", "write-outside"}, "unclassified stop")
    require(status["write-outside"] == (64 if name == "22b8a78ee926" else 0), "guard count")
    require(status["write-count"] == (96 if name == "4d4e36db91fc" else 0), "store count")
    return observed == scheduled, first is None


def experiment(dest=None):
    print("Unicorn", uc.__version__, "two CS aliases, two initial fills")
    checks()
    with (HERE/"outcomes.tsv").open(encoding="ascii") as f:
        reader = csv.reader(f, delimiter="\t")
        require(next(reader) == ["id", "observed", "scheduled", "rows_sha256"], "header")
        rows = list(reader)
        receipt = {name: fields for name, *fields in rows}
        require(len(receipt) == len(rows) == 12, "duplicate or missing specimen")
    report("original", sector(), dest, receipt, baseline=True)
    report("successor", fixed(), dest, receipt)
    records = {}
    for label, (image, _) in sorted(stale_fields().items()):
        records[label] = report(label, image, dest, receipt)
    require(not receipt, "unconsumed receipt")
    print("variants reaching all waits", sum(c for c, _ in records.values()),
          "variants passing", sum(p for _, p in records.values()))
    for label, (completed, _) in records.items():
        if not completed:
            print("INCOMPLETE", label, "see separate first-slash observations in follow.py")
    return records


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--save", type=Path, help="new TSV with every observation summary")
    p.add_argument("--require-complete", action="store_true", help="fail on a missing boundary")
    args = p.parse_args()
    if args.save is None:
        records = experiment()
    else:
        with args.save.open("xb") as f:
            f.write(b"id\tcs\tfill\tcase\tside\texpected\tstatus\tseen\ttext\tpage\tstate\n")
            records = experiment(f)
    if args.require_complete:
        require(all(c for c, _ in records.values()), "incomplete observations")


if __name__ == "__main__":
    main()
