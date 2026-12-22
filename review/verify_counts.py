"""Static receiver audit. Supply the pilot ZIP as the only argument. No extraction."""
import re
import struct
import sys
from collections import Counter
from hashlib import sha256
from io import BytesIO
from pathlib import Path
from zipfile import ZipFile, ZIP_DEFLATED, ZIP_STORED


def require(condition, subject):
    if not condition:
        raise ValueError(subject)


# Transcribed initial states and transformations from packet instructions and source.
rounds = {
    "": "cobalt iris sable opal cedar larch",
    "next/": "elm fir ash",
    "last/": "oak pine yew",
    "transfer/": "sum ties table send revision",
}
initial = dict(cobalt="a5c81100de02", iris="ae000aab72", sable="a71000115100",
               opal="3200aabb", cedar="aabb0000aa", larch="01030100",
               sum=struct.pack("<d", 2**24).hex(), ties=b"CAB".hex(),
               table="09", send="07", revision="01")
schema = {"elm": b"Q4", "fir": b"V3", "ash": b"K9"}
initial.update(dict.fromkeys(schema, "d50000ad"))
initial.update(dict.fromkeys(rounds["last/"].split(), "ab82c317"))


def expected(job, src):
    if job in {"cedar", "larch", "ash", "table", "send"}:
        return "HOLD", None
    if job in {"opal", "revision"}:
        require(int.from_bytes(src[:2], "little") * 10 == 500 if job == "opal"
                else src == b"\x01", job)
        return "NOOP", None
    out = bytearray(src)
    if job == "cobalt":
        out[2:4] = (513).to_bytes(2, "little")
    elif job == "iris":
        out[1:3] = (300).to_bytes(2, "big")
    elif job == "sable":
        out[4] = 31
    elif job in {"elm", "fir"}:
        out[1:3] = (258).to_bytes(2, {b"Q4": "big", b"V3": "little"}[schema[job]])
    elif job in {"oak", "pine", "yew"}:
        i = 2 if job == "pine" else 1
        out[i] = (src[i] & 0xc0) | 37
    elif job == "sum":
        out = struct.pack("<d", 2**24 + 1)
    elif job == "ties":
        out = sorted(src)
    else:
        raise ValueError(job)
    return "EDIT", bytes(out)


# This audit is about one recorded packet. Bind precisely those bytes
# before parsing a directory or trusting any member metadata.
PACKET = "902f200ac3f807daff8c81e0e09791b64489ff7c92de296824fbe4798cdf13c7"
if len(sys.argv) != 2:
    raise SystemExit("expected the original pilot archive")
path = Path(sys.argv[1])
require(path.is_file(), "regular archive required")
with path.open("rb") as stream:
    raw = stream.read(145310)
require(len(raw) == 145309 and sha256(raw).hexdigest() == PACKET, "unexpected pilot bytes")
with ZipFile(BytesIO(raw)) as z:
    entries = z.infolist()
    require(0 < len(entries) <= 2048, "inventory")
    require(len({i.filename.casefold() for i in entries}) == len(entries), "duplicate path")
    receivers = [i for i in entries if re.match(r"r\d+/", i.filename) and not i.is_dir()]
    require(0 < len(receivers) <= 1000, "receiver count")
    data = {}
    for i in receivers:
        require(i.compress_type in (ZIP_STORED, ZIP_DEFLATED) and i.file_size <= 8192, "member")
        with z.open(i) as stream:
            blob = stream.read(8193)
        require(len(blob) == i.file_size and len(blob) <= 8192, "member size")
        data[i.filename] = blob

inputs, outputs, records = {}, {}, set()
summary, statements = {}, set()
total = Counter()
for stage, names in rounds.items():
    counts = Counter()
    for r in range(6):
        base = f"r{r}/{stage}"
        jobs = names.split()[::1 if r < 3 else -1]
        tasks = data[base+"TASK"].decode().splitlines()[2 if stage == "next/" else 1:]
        require([line.split()[0] for line in tasks] == jobs, base+"task roster")
        text = data[base+"decisions.txt"].decode()
        records.add(base+"decisions.txt")
        statements.update(line for line in text.splitlines() if re.match(r"^[a-z]+ (EDIT|HOLD|NOOP) ", line))
        rows = re.findall(r"^([a-z]+) (EDIT|HOLD|NOOP) \u2014 \S.+$", text, re.M)
        require([name for name, _ in rows] == jobs and
                len(re.findall(r"\b(?:EDIT|HOLD|NOOP)\b", text)) == len(jobs), base+"decisions")
        for job, action in rows:
            path = base + job + "/"
            src = bytes.fromhex(initial[job])
            if job in schema:
                inputs[path+"payload/schema"] = schema[job]
                inputs[path+"payload/title"] = b"renamed" if job == "fir" else b"run"
            if job == "iris":
                inputs[path+"payload/west.bin"] = src
            filename = {"next/": "payload/frame.bin", "last/": "source.bin",
                        "transfer/": "in.bin", "": "payload/east.bin" if job == "iris"
                        else "payload/item.bin"}[stage]
            inputs[path+filename] = src
            wanted, out = expected(job, src)
            require(action == wanted, path+"wrong action")
            if out is not None:
                outputs[path+"out.bin"] = out
            counts[action] += 1
    total.update(counts)
    summary[stage or "opening"] = dict(counts)

for path, wanted in {**inputs, **outputs}.items():
    require(data.get(path) == wanted, path+" absent or altered")
misc = sorted(data.keys() - inputs.keys() - outputs.keys() - records)
# Pin the 24 TASKs and 122 other reviewed guidance files. Any extras also fail.
manifest = b"".join(p.encode()+b"\0"+sha256(data[p]).digest() for p in misc)
require(sha256(manifest).hexdigest() == "23f5b7f383c9fb962aca94ebce9f8809899ee10188ca2236ecc696df3f3863f8",
        "changed packet text, missing files or unexpected artifacts")
binaries = [b for p, b in inputs.items() if p.endswith(".bin")]
for stage, counts in summary.items():
    print(stage, counts)
print(len(records), "records,", sum(total.values()), "actions", dict(total))
print(len(statements), "unique decision lines,", len(inputs), "original files")
print(len(binaries), "binary inputs,", len(set(binaries)), "unique input byte strings")
print(len(outputs), "exact outputs,", len(set(outputs.values())), "unique output byte strings")
