import struct, sys

def main():
    if len(sys.argv) != 3:
        sys.exit("usage: script.py INPUT OUTPUT")
    with open(sys.argv[1], "rb") as f:
        data = f.read()
    if not data or len(data) % 12:
        sys.exit("error: input is empty or has an incomplete 12-byte record")
    recs = [data[i:i + 12] for i in range(0, len(data), 12)]
    sizes = [struct.unpack_from("<I", r, 8)[0] for r in recs]  # returned_bytes
    order = sorted(range(len(recs)), key=lambda i: -sizes[i])  # stable: ties keep input order
    with open(sys.argv[2], "xb") as out:  # fails if the output already exists
        out.write(b"".join(recs[i] for i in order))
    print(len(recs), sum(sizes), order[0] + 1)

main()
