"""QEMU display and memory observations for only the reviewed query fixture."""
from pathlib import Path
import sys
import time

sys.path.insert(0, str(Path(__file__).resolve().parent))
from layout import fixed, require
from assemble import assemble, LIVE
from trials import Machine, expected, passed
from firmware import stage, screen, vectors, SEA, SEAVGA, VGA, BOCHS, FLOPPY

# The final X makes the space after the last result an interior character.
KEYS = b"12:A5.?12:/?=FF:7.?/??=X"


def review(gate):
    from graph import call
    clean = fixed()
    require(assemble() == clean, "encoding disagreement")
    require(call(gate, clean[:LIVE])[-1] == "closed 235 248 16", "wrong relation")
    require(passed(Machine(clean, 0x7c0, 0xa5).run(KEYS)), "behavior disagreement")
    return clean


def observe(aux, bios, video, image):
    vm = stage(aux, bios, video, FLOPPY)
    vm.image = image
    (vm.base/"pbos.bin").write_bytes(image.ljust(FLOPPY, b"\0"))
    with vm:
        frames = expected(KEYS)
        transcript = ""
        ivt = None
        for n, frame in enumerate(frames):
            if n:
                letter = chr(KEYS[n-1])
                if letter == "?":
                    vm.qmp("send-key", keys=[dict(type="qcode", data=k)
                                             for k in ("shift", "slash")], **{"hold-time": 12})
                else:
                    vm.key(letter)
            transcript += frame.output.decode("ascii")
            deadline = time.monotonic() + (4 if n else 14)
            while True:
                time.sleep(.08)
                data = vm.dump()
                if (data[0x7c00:0x7e00] == image and data[0x7e00:0x7f00] == frame.page
                        and screen(vm, data).endswith(transcript.rstrip())):
                    if ivt is None:
                        ivt = vectors(data)
                    require(vectors(data) == ivt, "changed vectors")
                    break
                require(time.monotonic() < deadline, (n, screen(vm, data)[-90:], transcript))
        print(bios, video, vm.version["qemu"], len(frames), repr(transcript), flush=True)


if __name__ == "__main__":
    require(len(sys.argv) == 3, "path to locally built gate, additional ROM directory")
    sample = review(Path(sys.argv[1]).resolve(strict=True))
    for system in (SEA, BOCHS):
        for display in (VGA, SEAVGA):
            observe(Path(sys.argv[2]), system, display, sample)
