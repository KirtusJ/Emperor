"""Check the design, full result agreement and paired timings."""

import csv
from pathlib import Path
from statistics import median
import sys


def expect(ok, message):
    if not ok:
        raise ValueError(message)


ORDER = [(0,1,3,2), (1,2,0,3), (2,3,1,0), (3,0,2,1)]
PATHS = ["er01","plain","matrix","bulk"]
SIZES = {"emoji":669326, "layout":2318308, "ascii":1<<20,
         "random":1<<20, "late":1<<20}
COUNTS = {"emoji":623275,"layout":1974996,"ascii":1<<20,"late":3*(1<<17)}
SETUP = {"type":8000, "search":96, "receipt":96, "prepare":512}


def read(path):
    rows = {}
    words = {}
    with path.open("r",encoding="ascii",newline="") as f:
        for case, fn, r, pos, length, reps, elapsed, data in list(csv.reader(f))[1:]:
            r, pos, n, reps, elapsed, word = map(int,(r,pos,length,reps,elapsed,data))
            key = (case, fn, r)
            expect(key not in rows and elapsed>0 and 0<=r<12, key)
            if case=="setup":
                expect((pos,n,reps,word)==(0,0,SETUP[fn],0),key)
            else:
                expect(n==SIZES[case] and reps==(2*(1<<20)+n-1)//n,key)
                expect(pos==ORDER[r%4].index(PATHS.index(fn)),key)
                expect(0<=word<(8<<32) and word%(1<<32)<=n, key)
                if case in COUNTS:
                    expect(word%(1<<32)==COUNTS[case],key)
                expect(word==words.setdefault((case,fn),word),key)
            rows[key]=elapsed/(reps*(n or 1))
    expect(len(rows)==288,"expected 288 observations")
    seq=lambda name,fn: [rows[name,fn,j] for j in range(12)]
    for x in SETUP:
        print(x,"ns",round(median(seq("setup",x)),1))
    for case in SIZES:
        packed=words[case,"er01"]
        expect([words[case,fn] for fn in PATHS]==[packed]*3+[packed%(1<<32)],case)
        print(case,packed%(1<<32),packed>>32,"ns/B",
              *(round(median(seq(case,x)),4) for x in PATHS))
        for alt in PATHS[1:]:
            ratios=[x/y for x,y in zip(seq(case,"er01"),seq(case,alt))]
            print(alt,"ratio min median max",
                  *(round(f(ratios),4) for f in (min,median,max)),
                  "faster",sum(x<1 for x in ratios))


if __name__=="__main__":
    read(Path(sys.argv[1]) if len(sys.argv)>1 else Path(__file__).with_name("raw.csv"))
