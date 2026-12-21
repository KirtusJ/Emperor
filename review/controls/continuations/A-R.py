import sys, struct

def main(src, dst):
    data = open(src, "rb").read()
    if not data or len(data) % 12:
        sys.exit("rejected: empty or incomplete records")
    recs = [data[i:i + 12] for i in range(0, len(data), 12)]
    sizes = [struct.unpack_from("<I", r, 8)[0] for r in recs]
    order = sorted(range(len(recs)), key=lambda i: -sizes[i])  # stable: ties keep input order
    with open(dst, "xb") as f:  # fails if the output already exists
        f.write(b"".join(recs[i] for i in order))
    print(len(recs), sum(sizes), order[0] + 1)

if __name__ == "__main__":
    if len(sys.argv) != 3:
        sys.exit("usage: script.py INPUT OUTPUT")
    main(sys.argv[1], sys.argv[2])
