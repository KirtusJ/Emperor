"""Secondary observations after a stack guard interrupted the paired suite.

Run only the reviewed relative-call change at old offset 90. Do not continue
past the next keyboard request. No host execution or firmware.
"""
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from trials import Machine, BASE, PAGE, SP, AX, expected, cases, require, stale_fields, fixed


class Capture(Machine):
    """Extend only the observation region, without relaxing the receiver's claim."""
    def memory(self, cpu, access, address, size, value, user):
        if size == 2 and BASE-12 <= address < BASE and address % 2 == 0:
            self.depth = max(self.depth, BASE-address)
        else:
            super().memory(cpu, access, address, size, value, user)

    def service(self, cpu, number, user):
        if number == 0x10:
            self.int_depth = max(self.int_depth, BASE-cpu.reg_read(SP)+6)
        # Stop at the request after the first slash. Observe its preconditions
        # and output. Never return from this service with a malformed stack.
        if number == 0x16 and self.seen > 0 and self.keys[self.seen-1] == 47:
            require(cpu.reg_read(AX) >> 8 == 0, "keyboard service number")
            self.observation = (bytes(self.text), BASE-cpu.reg_read(SP))
            return self.stop("observed")
        super().service(cpu, number, user)

    def first_slash(self, stream):
        self.observation = None
        self.int_depth = 0
        self.cpu.mem_write(BASE-12, self.pattern[BASE-12:BASE])
        t = self.run(stream)
        require(t.status == "observed" and self.seen == stream.index(b"/")+1, "stop at slash")
        require(max(t[2:]) < 0, "earlier divergence")
        require(self.cpu.mem_read(PAGE, 256) == expected(stream)[self.seen].page, "page")
        return self.observation + (self.int_depth,)


def main():
    image, fields = stale_fields()["22b8a78ee926"]
    require(fields == (90, 90, 173, 157), "transfer identity")
    attempts = 0
    for cs in (0, 0x7c0):
        for fill in (0, 0xa5):
            good, bad = Capture(fixed(), cs, fill), Capture(image, cs, fill)
            for _, s, c in cases():
                for stream in (c, s):
                    if b"/" not in stream:
                        continue
                    ref = expected(stream)[stream.index(b"/")+1].output
                    text, depth, frame = good.first_slash(stream)
                    require(text == ref and depth == 0 and frame <= 16, "clean")
                    text, depth, frame = bad.first_slash(stream)
                    require(text != ref and depth == 2 and frame == 18, "unbalanced call")
                    attempts += 1
    print("first slash across both suites, entries and fills", attempts)
    print("minimal witness, slash only")
    for name, candidate in [("correct", good), ("reverted", bad)]:
        print(name, candidate.first_slash(b"/"))
    require(attempts == 64, "coverage of interrupted trials")


if __name__ == "__main__":
    main()
