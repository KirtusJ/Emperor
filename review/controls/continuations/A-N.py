import struct
import sys

REC = 12


def main(src, dst):
    with open(src, "rb") as f:
        data = f.read()
    if not data:
        sys.exit("error: input is empty")
    if len(data) % REC:
        sys.exit(f"error: incomplete record ({len(data)} bytes is not a multiple of {REC})")
    recs = [data[i:i + REC] for i in range(0, len(data), REC)]
    sizes = [struct.unpack_from("<I", r, 8)[0] for r in recs]
    # stable sort on the negated key: descending, ties keep incoming order
    order = sorted(range(len(recs)), key=lambda i: -sizes[i])
    with open(dst, "xb") as f:  # fails if the output already exists
        f.write(b"".join(recs[i] for i in order))
    print(len(recs), sum(sizes), order[0] + 1)


if __name__ == "__main__":
    if len(sys.argv) != 3:
        sys.exit("usage: script.py INPUT OUTPUT")
    main(sys.argv[1], sys.argv[2])
