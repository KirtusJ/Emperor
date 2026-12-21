"""Position examples relative to raw bytes, plus optional local manifests."""
from pathlib import Path
from subprocess import run
from tempfile import TemporaryDirectory
from argparse import ArgumentParser
from hashlib import sha256

HERE = Path(__file__).resolve().parent
P = HERE.parent
MAX = 2**64 - 1


def execute(cmd, inp, status=0):
    r = run(cmd, input=inp, capture_output=True, timeout=60)
    if r.returncode != status or (status and r.stdout):
        raise ValueError((cmd, status, r.returncode, r.stdout[:80], r.stderr[:80]))
    return r.stdout


def manifests(args):
    synthetic = b"".join(b"./\xff%d\0" % k for k in range(1024))
    positions = [4*(i+1) + sum(len(str(j)) for j in range(i+1))-1 for i in range(1024)]
    if positions[-1] != 7081 or synthetic[7081:] != b"\0":
        raise ValueError("terminator arithmetic")
    yield synthetic, positions
    # A newline is an ordinary path byte. The first terminator is at 32768.
    yield b"\xff\n" + b"x"*32766 + b"\0\0z", [32768, 32769]
    yield b"", []
    for path in args.manifest:
        with path.open("rb") as f:
            data = f.read((16 << 20) + 1)
        if len(data) > (16 << 20) or not data.endswith(b"\0"):
            raise ValueError("expected a nonempty, terminated manifest up to 16 MiB")
        lengths = [len(x)+1 for x in data.split(b"\0")[:-1]]
        import itertools
        ends = [n-1 for n in itertools.accumulate(lengths)]
        print(sha256(data).hexdigest(), len(data), len(ends), ends[0], ends[len(ends)//2], ends[-1])
        yield data, ends


def main():
    p = ArgumentParser()
    p.add_argument("tool", type=Path)
    p.add_argument("reader", type=Path)
    p.add_argument("manifest", nargs="*", type=Path)
    args = p.parse_args()
    tool, reader = (x.resolve(strict=True) for x in (args.tool, args.reader))
    nul = HERE / "terminators.ft01"
    scalar = P.parent / "applications/utf8/scalars.ft01"
    files = [(nul, d, marks, 0) for d,marks in manifests(args)]
    files += [
        (P/"whitespace/diagnostics.ft01", b" \t"+b" "*40000+b"!\n", [40002], 0),
        (scalar, b"\xc2A\xef\xbf\xbd\xc2", [0,1,2,5], 1),
    ]
    valid = ("🌑A" * 8192 + "B").encode()
    starts = [0]
    for c in valid.decode():
        starts.append(starts[-1]+len(c.encode()))
    files.append((scalar,valid,starts[:-1],0))
    passes = 0
    refusals = 0
    with TemporaryDirectory() as home:
        rows = Path(home)/"rows"
        for mode in ("p32","p64"):
            for pol,raw,marks,state in files:
                data = execute([tool,"derive",mode],pol.read_bytes())
                rows.write_bytes(data)
                call = [reader,mode,pol,rows]
                n = len(marks)
                for k in sorted({0,1,n//2,max(0,n-1),n,n+1,MAX}):
                    loc = str(marks[k]) if k < n else "-"
                    want = f"{len(raw)}\t{n}\t{state}\t{loc}\n".encode()
                    for op in ("select","verify-select"):
                        got = execute(call+[op,str(k)],raw)
                        if want != got:
                            raise ValueError((mode,pol,len(raw),op,k,got,want))
                        passes += 1
            for extra in [["select"],["SELECT","2"],["select","1","1"]] + [
                    ["verify-select",k] for k in ["","-1","+1"," 2","00","1e2","0xff",str(MAX+1)]]:
                execute(call+extra,b"",3)
                refusals += 1
            rows.write_bytes(execute([tool,"derive",mode],nul.read_bytes()))
            execute(call+["verify-select","0"],b"\0",2)
            refusals += 1
    print(passes,"native queries,",refusals,"refusals")


if __name__ == "__main__":
    main()
