import struct
import sys

REC = struct.Struct("<3I")  # body bytes, text chars, bytes delivered to guest


def main():
    if len(sys.argv) != 3:
        sys.exit("usage: script.py INPUT OUTPUT")
    with open(sys.argv[1], "rb") as f:
        data = f.read()
    if not data or len(data) % REC.size:
        sys.exit("rejected: input is empty or has an incomplete record")
    recs = [data[i:i + REC.size] for i in range(0, len(data), REC.size)]
    sizes = [REC.unpack(r)[2] for r in recs]
    order = sorted(range(len(recs)), key=lambda i: -sizes[i])  # stable: ties keep input order
    with open(sys.argv[2], "xb") as f:  # fails if the output already exists
        f.write(b"".join(recs[i] for i in order))
    print(len(recs), sum(sizes), order[0] + 1)


if __name__ == "__main__":
    main()
