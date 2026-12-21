"""Local reader evidence. Data only, including all optional input files."""

import argparse
import os
from pathlib import Path
from runpy import run_path
from subprocess import run
import random


ROOT = Path(__file__).resolve().parent


def linked(path):
    read = run_path(str(ROOT.parent / "blocks" / "linked.py"))
    blob = path.read_bytes()
    entries = list(read["symbols"](blob))
    for name, abi in [(b"archive_win64","windows"),(b"archive_sysv64","sysv")]:
        (_, offset, room, flags), = [e for e in entries if e[0]==name]
        want = (ROOT / (abi + ".bin")).read_bytes()
        if not 0<len(want)<=room or flags & 0xA0000000 != 0x20000000:
            raise ValueError("section attributes or size")
        if blob[offset:offset+len(want)]!=want:
            raise ValueError("link mismatch")
        print(path.name, abi, len(want), "exact bytes")


def cases(paths):
    for item in [b"", b"From ", b"From", b">From ", b"\nFrm ",
                 b"note\nFrom sender\n", b"not\neFrom sender\n",
                 b"\x00From \nFrom \x00\n\rFrom \nFrom\r\n",
                 b"From \n"*50000, b"\xef\xbb\xbfFrom \nFrom\t"]:
        yield "fixture", item
    for end in range(6):
        yield "cut", b"-"*(8190-end)+b"\nFrom "
    rng=random.Random(30907)
    for n in [0,1,7,31,256,4095]:
        yield "mixed", b"\n".join(rng.choice([b"",b"F",b"From ",b">From "])+rng.randbytes(j%97) for j in range(n))
    for path in paths:
        yield path.name, path.read_bytes()


def main():
    parser=argparse.ArgumentParser()
    parser.add_argument("--pe",nargs="+",type=Path)
    parser.add_argument("--reader",type=Path)
    parser.add_argument("--grep",type=Path)
    parser.add_argument("path",type=Path,nargs="*")
    args=parser.parse_args()
    if args.pe:
        for p in args.pe:
            linked(p.resolve(strict=True))
    if not args.reader:
        if not args.pe or args.path or args.grep:
            parser.error("give --reader for live checks")
        return
    binary=args.reader.resolve(strict=True)
    n=0
    for name,data in cases(args.path):
        total=sum(s.startswith(b"From ") for s in data.split(b"\n"))
        output=str(total).encode()+b"\n"
        result=run([binary],input=data,capture_output=True,timeout=25)
        if result.returncode or result.stdout!=output:
            raise ValueError((name,total,result.returncode,result.stdout[:48]))
        if args.grep:
            ref=run([args.grep.resolve(strict=True),"-U","-a","-c","^From "],
                    env=dict(os.environ, LC_ALL="C"),input=data,capture_output=True,timeout=25)
            if ref.returncode!=int(total==0) or ref.stdout!=output:
                raise ValueError(("grep",name,total,ref.returncode,ref.stdout[:48]))
        n+=1
        if n>22:
            print(name,len(data),total)
    print(n,"byte streams checked, GNU grep",bool(args.grep))


if __name__=="__main__":
    main()
