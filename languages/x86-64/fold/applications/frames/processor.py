"""Offline emulation of just the reviewed binaries. Python 3.11+, Capstone and Unicorn."""
import hashlib
import importlib.util
from pathlib import Path
import random

ROOT = Path(__file__).resolve().parent
spec = importlib.util.spec_from_file_location("byte_trials", ROOT.parent / "utf8" / "processor.py")
fixture = importlib.util.module_from_spec(spec)
spec.loader.exec_module(fixture)
digest = {
    "sysv": "8d5f30834ba573a2ef7df54dc8d85bcf8add3e4a77adf940288be8caa58a68e9",
    "windows": "ddd7e089448fa49938581c738ae705c48f9d029ec999583e026c6d0edc787c03",
}
seeds = (0, 1, 2, 3, 4, 5, 9, 10, 11, 12)


def step(q, x):
    if x == 126:
        return 1, q == 5
    if q == 0:
        return 0, False
    if q >= 9:
        return q - 7, False
    if x == 125:
        return min(12, q + 8), False
    return min(5, q + 1), False


profiles = [
    (abi, abi, pin, seeds, step) for abi, pin in digest.items()
]
detail = {
    "mask-sysv": "347b186e20d7abc6b4452219af0aa7f910956a20f19224f6e8e72549f99b90db",
    "independent-sysv": "d2d983bd33fcbe413398f83ffcd4ace765cb7c06e710e1c1842baae667c7ef0f",
    "dependent-sysv": "9ccffd2144b29ae2cbf068aaa507dbfe9a94b871ea691a0cbe0379b5c6a65055",
    "mask-windows": "c3e1536a80c5436b40243b1f4f2b3bf2accdb64cedc0098c8fd6bb6455750176",
    "independent-windows": "c4ba31349cc0764377e79fbfd63e82570ad8bf322d291b119ffdb8430ba4671a",
    "dependent-windows": "9ecefd4c601e9b2070ffa521d69010705c49eb04579a4351d60fbf45ffb30e83",
    "sysv": "42ec1235448b5e25b20636b3651f395658e78e05ea2dc131fc336e9b7c995a08",
    "windows": "71f2a399c5d7767f7077221160e929aec208f539dc4b6bc5e17bb08a5fc92002",
    "inert-sysv": "914df26858e7bdfe05f41b8237f7ecd962c6f92bde4afd2517fa5612592aff9d",
    "inert-windows": "940307c8412b0c6ae08c8ac023813d8c899aa81f91b9dcf941f4448786fd67aa",
}


def full(q, x):
    if x == 126:
        return 1, q == 5
    if x == 125 and q < 8:
        return q + 8, False
    length_code = q & 7
    return min(5, length_code + 1) if length_code else 0, False


for name, pin in detail.items():
    profiles.append(("detail/" + name, name.split("-")[-1], pin,
                     (*range(6), *range(8, 14)), full))


def main():
    rng = random.Random(10127)
    for label, abi, pin, states, advance in profiles:
        code = (ROOT / (label + ".bin")).read_bytes()
        fixture.require(hashlib.sha256(code).hexdigest() == pin, "wrong binary")
        machine, log = fixture.build(abi, code)
        n = 0
        corpus = [b"", *(bytes([i]) for i in range(256)), b"~123}}~", b"~1234}~1234~",
                  bytes(range(256)), (b"~123}}~}" * 512), rng.randbytes(4095)]
        for seed in states:
            for data in corpus:
                state = seed
                total = 0
                for x in data:
                    state, event = advance(state, x)
                    total += event
                for right in (False, True):
                    fixture.trial(machine, log, rng, abi, seed, data, right, (state << 32) | total)
                    n += 1
        print(label, n, "calls with varied upper bits, flags, read locations and preserved registers")


if __name__ == "__main__":
    main()
