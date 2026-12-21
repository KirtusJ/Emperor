"""Test the fixed comparison, with no VM or firmware involved."""
import hashlib
from receipt import EXPECTED, require, sector


def check():
    original = sector()
    data = bytearray(original)
    count = 0
    for index, old in enumerate(original):
        for value in range(256):
            if value == old:
                continue
            data[index] = value
            require(hashlib.sha256(data).hexdigest() != EXPECTED, "unexpected digest match")
            count += 1
        data[index] = old
    print("single-byte substitution digests different", count)


if __name__ == "__main__":
    check()
