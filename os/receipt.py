"""Static receipt of the monitor. Read proposed bytes only as data."""
from pathlib import Path
import hashlib

ROOT = Path(__file__).resolve().parent
# The expectation is from e7ce458, recorded before submission.
EXPECTED = "d7b866bc849aa2e49a5675709ee80d50074d17cebb2eaff04493acfcee8a864b"
SIZE = 512
END = 0xb7


def require(condition, message):
    if not condition:
        raise ValueError(message)


def sector():
    # Only this fixed local path is used. The bytes checked here are the bytes
    # to stage. Never reopen a supplied file later for boot.
    with (ROOT / "pbos.bin").open("rb") as stream:
        data = stream.read(SIZE + 1)
    require(len(data) == SIZE, "expected one sector")
    require(data[END:] == bytes(510-END) + b"\x55\xaa", "padding or signature")
    require(hashlib.sha256(data).hexdigest() == EXPECTED, "unexpected sector")
    return data


if __name__ == "__main__":
    print(len(sector()), EXPECTED)
