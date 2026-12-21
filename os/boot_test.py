"""Compare a reviewed floppy with its key model and a separate BIOS-only control."""
import random
import time
from machine import Machine, Control
from model import Model
from receipt import require


def differences(before, after, start, end):
    if before[start:end] == after[start:end]:
        return set()
    return {i for i in range(start, end) if before[i] != after[i]}


def inspect(before, after):
    # The only allowances are BDA, the stack, the page under test, visible VGA
    # and the separately identified firmware pages.
    for lo, hi in [(0, 0x400), (0x500, 0x7000), (0x7c00, 0x7e00), (0x7f00, 0xb8000),
                   (0xb8000 + 4000, 0xc0000)]:
        require(before[lo:hi] == after[lo:hi], f"unexpected change in {lo:x}..{hi-1:x}")
    return differences(before, after, 0xc0000, 0x100000)


def run(kind, sequence):
    control = kind == Control
    changed = set()
    with kind() as vm:
        model = Model()
        initial = vm.ready()
        require(initial[0x7e00:0x7f00] == model.page, "initial page")
        screen = vm.text(initial)
        print(kind.__name__, vm.version["qemu"], screen[:80].strip(), flush=True)
        index = screen.rindex(">")
        for chunk in sequence:
            for c in chunk:
                model.key(ord(c))
                if control:
                    model.page[:] = bytes(256)
                vm.key(c)
            deadline = time.monotonic() + 3
            while True:
                time.sleep(.08)
                state = vm.dump()
                screen = vm.text(state)
                expected = model.text
                if screen[index:].rstrip() == expected.rstrip():
                    break
                if time.monotonic() > deadline:
                    raise AssertionError((screen[index:].rstrip()[-120:], expected[-120:]))
            require(state[0x7e00:0x7f00] == model.page, "workspace")
            changed.update(inspect(initial, state))
            if not control:
                print("keys", len(chunk), "display tail", screen[index:].rstrip()[-45:])
    return changed


if __name__ == "__main__":
    rng = random.Random(1809)
    trials = [
        ["=", "00:41.42.=", "00:42.41.=", "00://", "FF:AA.BB.FF://", "12ab.01:/"],
        ["FF" + "." * 256 + "=", "00://FF:/"],
        ["".join(rng.choices("0123456789ABCDEF:./=agh", k=60)) for _ in range(4)],
    ]
    observed = set()
    for group in trials:
        observed.update(run(Control, group))
    print("upper addresses varied in control", len(observed), flush=True)
    actual = set()
    for group in trials:
        actual.update(run(Machine, group))
    extra = sorted(actual - observed)
    print("upper addresses varied in monitor", len(actual), "extra", len(extra))
    print("same changed upper addresses", observed == actual)
    to_pages = lambda group: {x // 256 * 256 for x in group}
    print("control pages", list(map(hex, sorted(to_pages(observed)))))
    print("monitor pages", list(map(hex, sorted(to_pages(actual)))))
    # Only for this SeaBIOS build. These 256-byte windows had writes from
    # firmware PCs in a separate TCG trace. Keep the exact disagreement above.
    witnessed = {0xe8500, 0xe8600, 0xe8c00, 0xe8d00, 0xe8e00}
    require(to_pages(actual | observed) <= witnessed, "new firmware page, investigate")
    print("passed", sum(len(c) for g in trials for c in g), "keys per image")
