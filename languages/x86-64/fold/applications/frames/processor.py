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


def main():
    rng = random.Random(10127)
    for abi, pin in digest.items():
        code = (ROOT / (abi + ".bin")).read_bytes()
        fixture.require(hashlib.sha256(code).hexdigest() == pin, "wrong binary")
        machine, log = fixture.build(abi, code)
        n = 0
        corpus = [b"", *(bytes([i]) for i in range(256)), b"~123}}~", b"~1234}~1234~",
                  bytes(range(256)), (b"~123}}~}" * 512), rng.randbytes(4095)]
        for seed in seeds:
            for data in corpus:
                state = seed
                total = 0
                for x in data:
                    state, event = step(state, x)
                    total += event
                for right in (False, True):
                    fixture.trial(machine, log, rng, abi, seed, data, right, (state << 32) | total)
                    n += 1
        print(abi, n, "calls with varied upper bits, flags, read locations and preserved registers")


if __name__ == "__main__":
    main()
