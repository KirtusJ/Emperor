"""Two P64F policies for a rack-consistent stream of ordinary frames."""
import sys,hashlib
from pathlib import Path
def part(k,q,b):
    r,p=divmod(b,16)
    if q>k or not 1<=r<=10 or p>r:return 7,0
    if q==0:
        if r!=10:return 7,0
        return (0,1) if p==10 else (1+(10-p)%k,0)
    return (0,1) if q==1+r%k else (7,0)
out=Path(sys.argv[1])
for k in (3,4):
    rows=bytearray(2048)
    policy=bytearray(b'FT01\x07')
    for q in range(8):
        prev=None
        for b in range(256):
            s,e=part(k,q,b)
            rows[b*8+q]=(s<<3)|(e<<6)
            if prev==(s,e):policy[-3]=b
            else:policy.extend([b,s,e])
            prev=(s,e)
    for suffix,data in [('rows',rows),('ft01',policy)]:
        path=out/('mod'+str(k)+'.'+suffix)
        if path.exists():
            if path.read_bytes()!=data:raise ValueError(path)
        else:path.write_bytes(data)
        print(path.name,len(data),hashlib.sha256(data).hexdigest())
