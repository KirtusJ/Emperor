"""Run with Python 3.14 and bagit==1.9.0. Uses only disposable synthetic files."""
import hashlib, json, logging, platform, shutil, tempfile
from pathlib import Path
import bagit

PAYLOAD = "manifest-sha256.txt"
TAGS = "tagmanifest-sha256.txt"
OUTPUT = b"total=8\n"
NOTE = b"Review A.\n"
A, B = b"3,5\n", b"5,3\n"

def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()

def manifest(root, name, files):
    lines = [f"{digest(root/f)} {f}\n" for f in files]
    (root/name).write_bytes("".join(lines).encode())

def build(root, form, raw, note=NOTE):
    root.mkdir()
    if form == "0.97":
        (root/"input.csv").write_bytes(raw)
        (root/"output.txt").write_bytes(OUTPUT)
        bag = bagit.make_bag(str(root), {"Bagging-Date": "2026-01-01"}, checksums=["sha256"])
        (root/"review.txt").write_bytes(note)
        bag.save()  # Include review.txt in the tag manifest.
    else:
        (root/"data").mkdir()
        (root/"data/input.csv").write_bytes(raw)
        (root/"data/output.txt").write_bytes(OUTPUT)
        (root/"review.txt").write_bytes(note)
        (root/"bagit.txt").write_bytes(b"BagIt-Version: 1.0\nTag-File-Character-Encoding: UTF-8\n")
        manifest(root, PAYLOAD, ["data/input.csv", "data/output.txt"])
        manifest(root, TAGS, ["bagit.txt", PAYLOAD, "review.txt"])
    assert bagit.Bag(str(root)).tags["BagIt-Version"] == form
    assert (root/"data/input.csv").read_bytes() == raw
    assert b"review.txt" in (root/TAGS).read_bytes()

def expected(root):
    names = sorted(p.relative_to(root).as_posix() for p in root.rglob("*") if p.is_file())
    return digest(root/PAYLOAD), digest(root/TAGS), names

def validate(root):
    try:
        return bagit.Bag(str(root)).validate(fast=False, completeness_only=False), ""
    except bagit.BagError as exc:
        return False, type(exc).__name__ + " " + str(exc).replace(str(root), "<case>")

def record(**fields):
    print(json.dumps(fields, sort_keys=True))

# Expected flags in order: full validation, same payload manifest, same tag manifest, same paths.
cases = {"intact": "1111", "input_change": "0111", "payload_added": "0110",
         "payload_removed": "0110", "loose_tag": "1110", "covered_tag_change": "0111",
         "other_bag": "1001", "other_review": "1101"}

def exercise(base, form):
    original = base/"original"
    build(original, form, A)
    frozen = expected(original)  # Outside subsequently presented trees.
    record(form=form, frozen_payload=frozen[0], frozen_tags=frozen[1], paths=frozen[2])
    for name, target in cases.items():
        root = base/name
        if name == "other_bag":
            build(root, form, B)
        elif name == "other_review":
            build(root, form, A, b"Review B.\n")
        else:
            shutil.copytree(original, root)
            if name == "input_change":
                (root/"data/input.csv").write_bytes(B)
            elif name == "payload_added":
                (root/"data/extra.txt").write_bytes(b"extra\n")
            elif name == "payload_removed":
                (root/"data/input.csv").unlink()
            elif name == "loose_tag":
                (root/"loose.txt").write_bytes(b"Reviewed by someone else.\n")
            elif name == "covered_tag_change":
                (root/"review.txt").write_bytes(b"Review B.\n")
        assert (root/"data/output.txt").read_bytes() == OUTPUT
        valid, detail = validate(root)
        payload, tags, paths = [a == b for a,b in zip(frozen, expected(root), strict=True)]
        record(form=form, case=name, full=valid, payload_match=payload, tag_match=tags,
               names_match=paths, detail=detail)
        actual = "".join(str(int(v)) for v in (valid, payload, tags, paths))
        if actual != target:
            raise AssertionError((form, name, target, actual))

if __name__ == "__main__":
    if not __debug__ or bagit.VERSION != '1.9.0':
        raise RuntimeError('Run with assertions enabled and bagit==1.9.0')
    logging.getLogger("bagit").setLevel(logging.ERROR)
    record(python=platform.python_version(), os=platform.system(), bagit=bagit.VERSION,
           module_sha256=digest(Path(bagit.__file__)), script_sha256=digest(Path(__file__)))
    with tempfile.TemporaryDirectory(dir=Path(__file__).resolve().parent) as folder:
        base = Path(folder)
        raw = base/"raw"
        raw.mkdir()
        (raw/"input.csv").write_bytes(A)
        (raw/"output.txt").write_bytes(OUTPUT)
        ok, error = validate(raw)
        record(case="unbagged", full=ok, detail=error)
        assert not ok and "bagit.txt" in error
        default = bagit.make_bag(str(raw))
        ok, error = validate(raw)
        record(case="bagged_defaults", form=default.tags["BagIt-Version"],
               manifests=sorted(p.name for p in raw.glob("manifest-*.txt")), full=ok, detail=error)
        assert ok and (raw/"data/input.csv").read_bytes() == A
        assert (raw/"data/output.txt").read_bytes() == OUTPUT
        for form in ("0.97", "1.0"):
            (base/form).mkdir()
            exercise(base/form, form)
