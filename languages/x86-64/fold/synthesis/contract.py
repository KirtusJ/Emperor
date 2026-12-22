"""Adverse CLI, budget and publication cases. Does not execute a proposal."""
from pathlib import Path
import os
from subprocess import run, Popen, PIPE
import sys
from tempfile import TemporaryDirectory

HERE=Path(__file__).resolve().parent
CHALLENGE=HERE/"programs/interlock"
SRC=CHALLENGE/"policy.ft01"


def main(tool):
    with TemporaryDirectory() as d:
        root=Path(d)
        target=root/"trial"
        base=[tool,SRC,target]
        def check(args,expected):
            p=run(args,stdout=PIPE,stderr=PIPE,timeout=12)
            if p.returncode!=expected or target.exists():
                raise ValueError(args,p.returncode,p.stderr[:96])
        for args in (["--factor","--small"],["--seed","0"],["--seed","1","--seed","9"],
                     ["--attempts","0"],["--steps","7"],["--tries","65"],["--steps","100000000"],
                     ["--from",CHALLENGE/"sysv.bin","ef0"],["--small","--small"]):
            check([*base,*args],3)
        check([tool,"--cost",CHALLENGE/"sysv.bin","er01","extra"],3)
        check([*base,"--from",CHALLENGE/"windows.bin","er01"],2)
        # More states or sampled equivalence classes than the array model.
        start=[*base[2:],"--from",CHALLENGE/"sysv.bin","er01"]
        many=b"FT01\x10"+bytes([255,0,0])*17
        complex_table=bytearray(b"FT01\x0f")
        for q in range(16):
            last=None
            for x in range(256):
                value=((x>>(q%2*4))&15,0)
                if last==value:complex_table[-3]=x
                else:complex_table.extend([x,*value])
                last=value
        for sample in (many,complex_table,b"FT01\0"+bytes([0,0,0,255,0,0]),SRC.read_bytes()+b"\0",b"X"*12294):
            path=root/"oversized"
            path.write_bytes(sample)
            check([tool,path,*start],2)
            check([tool,path,target,"--factor"],2)
        if hasattr(os,"mkfifo"):
            path=root/"pipe"
            os.mkfifo(path)
            check([tool,path,target,"--factor"],3)
        check([tool,HERE/"programs/words/policy.ft01",target,"--factor"],1)
        # Two honest writers choose the same previously absent name.
        jobs=[Popen([*base,"--factor"],stdout=PIPE,stderr=PIPE) for _ in range(2)]
        for proc in jobs:
            proc.communicate(timeout=15)
        if sorted(p.returncode for p in jobs)!=[0,3]:
            raise ValueError("concurrent writer")
        expected={p.name:p.read_bytes() for p in CHALLENGE.iterdir()}
        expected["COMPLETE"]=b"ER01\n"
        def snapshot():
            return {p.name:p.read_bytes() for p in target.iterdir()}
        if expected!=snapshot():
            raise ValueError("incorrect first result")
        refused=run([*base,"--factor"],capture_output=True,timeout=10)
        if refused.returncode!=3 or expected!=snapshot():
            raise ValueError("stale result overwritten")
        # An incomplete directory cannot be reused or silently completed.
        partial=root/"unfinished"
        partial.mkdir()
        (partial/"sysv.bin").write_bytes(b"partial")
        p=run([tool,SRC,partial,"--factor"],capture_output=True,timeout=10)
        if p.returncode!=3 or sorted(f.name for f in partial.iterdir())!=["sysv.bin"]:
            raise ValueError("partial result accepted")
        print("argument, budget, malformed policy, method, freshness and concurrent publication controls passed")


if __name__=="__main__":
    main(Path(sys.argv[1]).resolve(strict=True))
