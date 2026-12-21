"""Emulate only the reviewed member counters. Requires Capstone and Unicorn."""
import hashlib
import importlib.util
from pathlib import Path
import random

ROOT = Path(__file__).resolve().parent
spec = importlib.util.spec_from_file_location("byte_trials", ROOT.parent / "utf8" / "processor.py")
fixture = importlib.util.module_from_spec(spec)
spec.loader.exec_module(fixture)
PINS = {
    "sysv": "d0af6b65fd047bf5d3e4ac10a5ceac0d689dadc57596eb1e7e5ef3167629a0bd",
    "windows": "86fedf2e7e04e4599ef674997e3e40da2a2ecb181c70d523c7fbdfd78843b2c1",
}


def reference(seed, data):
    quoted, escaped = bool(seed), seed == 3
    events = 0
    for b in data:
        if escaped:
            escaped = False
        elif b == 34:
            quoted = not quoted
        elif quoted:
            escaped = b == 92
        elif b == 58:
            events += 1
    return ((3 if escaped else int(quoted)) << 32) | events


def main():
    rng = random.Random(320007)
    for abi, pin in PINS.items():
        code = (ROOT / (abi + ".bin")).read_bytes()
        fixture.require(hashlib.sha256(code).hexdigest() == pin, "wrong binary")
        machine, log = fixture.build(abi, code)
        n = 0
        corpus = [b"", *(bytes([i]) for i in range(256)), b'{"a:b":0}',
                  bytes(range(256)), bytes([34, 92, 34, 58, 34, 58])*682,
                  b":" * 4096, rng.randbytes(4095)]
        for seed in (0, 1, 3):
            for data in corpus:
                for right in (False, True):
                    fixture.trial(machine, log, rng, abi, seed, data, right, reference(seed, data))
                    n += 1
        print(abi, n, "calls with varied upper bits, flags, read locations and preserved registers")


if __name__ == "__main__":
    main()
