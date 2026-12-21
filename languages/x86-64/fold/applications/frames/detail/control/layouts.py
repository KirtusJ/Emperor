"""Replay three recorded compiler layouts. No input is executed as native code."""
from argparse import ArgumentParser
from hashlib import sha256
from pathlib import Path
from tempfile import TemporaryDirectory
import subprocess

HERE = Path(__file__).resolve().parent
PIN = "99968870548c6ad4c6582802d5e31bc7adffe201cc714915c248fed112970d05"
# Label, code VA, CLASS VA, GROUP VA, digest of code window plus tables,
# first 110 bytes from the local benchmark symbol. Common tables in layout.bin.
SAMPLES = (
    ("A", 0x14000a0f0, 0x1400beb0c, 0x1400bfc0c,
     "aebcaa6b843e83b354006734a46c3035fb17c775c62f28fe426dc50b8b85b3e2",
     "564883ec204531c985d2744d89d0488d15074a0b004c8d15005b0b004531db904489ce46"
     "0fb60c19450fb60c114183e103450fb6c04183e00f4f8d0481470fb604024589c141c1e9"
     "044101f1722049ffc34c39d875ca4589c94180e00f410fb6c048c1e0204c09c84883c420"
     "5ec3"),
    ("B", 0x140008430, 0x1400bd0ec, 0x1400be1ec,
     "1ddb3fc9f4d0e86c868f16bd0fe5ec657814e2f4f151b11d0c0dee8ef09bd436",
     "564883ec204531c985d2744d89d0488d15a74c0b004c8d15a05d0b004531db904489ce46"
     "0fb60c19450fb60c114183e103450fb6c04183e00f4f8d0481470fb604024589c141c1e9"
     "044101f1722049ffc34c39d875ca4589c94180e00f410fb6c048c1e0204c09c84883c420"
     "5ec3"),
    ("C", 0x140002e99, 0x1400bb02c, 0x1400bc12c,
     "f671e48c13047bea7b1a001192cca40aa07935b38640d2a3d877829f777eb651",
     "564883ec204531c985d2744c89d0488d157e810b004c8d1577920b004531db4489ce460f"
     "b60c19450fb6c04183e00f450fb60c114183e1034f8d0481470fb604024589c141c1e904"
     "4101f1722049ffc34c39d875ca4589c94180e00f410fb6c048c1e0204c09c84883c4205e"
     "c348"),
)
FIELDS = (17, 24)


def require(ok, detail):
    if not ok:
        raise ValueError(detail)


def disp(block, i):
    return int.from_bytes(block[i:i+4], "little", signed=True)


def compare(ref, code, pc, classes, groups):
    require(len(code) == 110, "code window")
    require((code[14:17], code[21:24]) == (b"\x48\x8d\x15", b"\x4c\x8d\x15"), "address form")
    for i, target in zip(FIELDS, (classes, groups)):
        require(pc+i+4+disp(code, i) == target, "wrong table address")
    changed = {i for i, b in enumerate(code) if ref[i] != b}
    return len(changed), len(changed - {i+j for i in FIELDS for j in range(4)})


def replay(directory, name, ref, code):
    text = (HERE / "Control.lean").read_text("utf-8")
    for i in FIELDS:
        offsets = hex(disp(ref, i)), hex(disp(code, i))
        literals = tuple(",".join(f"0x{x:02x}" for x in src[i:i+4]) for src in (ref, code))
        for src, dst in (literals, offsets):
            require(text.count(src) == 1, "unexpected model revision")
            text = text.replace(src, dst)
    with TemporaryDirectory() as tmp:
        path = Path(tmp).resolve() / ("Layout" + name + ".lean")
        path.write_text(text, encoding="utf-8")
        p = subprocess.run(["lake", "env", "lean", "-s", "64000", "--run", path],
                           capture_output=True, timeout=210, cwd=directory)
    suffix = (HERE.parent / "spans.ft01").read_bytes() + (HERE.parent / "windows.sf01").read_bytes()
    require(not p.stderr and p.returncode == 0 and p.stdout == code + ref[110:] + suffix,
            (name, p.returncode, p.stdout[:100], p.stderr[:180]))
    print(name, "Lean fixture bytes", len(p.stdout))


def main():
    ap = ArgumentParser()
    ap.add_argument("--lean", type=Path)
    args = ap.parse_args()
    ref = (HERE / "layout.bin").read_bytes()
    require(sha256(ref).hexdigest() == PIN, "base")
    for name, pc, classes, groups, digest, recorded in SAMPLES:
        code = bytes.fromhex(recorded)
        require(sha256(code + ref[110:]).hexdigest() == digest, "sample")
        diff = compare(ref, code, pc, classes, groups)
        require(diff == {"A": (2, 0), "B": (4, 0), "C": (84, 80)}[name], "changed layout")
        for index in FIELDS:
            bad = bytearray(code)
            bad[index] ^= 1
            try:
                compare(ref, bad, pc, classes, groups)
            except ValueError:
                continue
            raise ValueError("unbound displacement")
        print(name, "changed, outside address fields", diff)
        if diff[1]:
            print(name, "instruction layout out of scope")
        elif args.lean:
            replay(args.lean, name, ref, code)


if __name__ == "__main__":
    main()
