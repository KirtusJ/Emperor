"""Identify the names and bytes of an ordinary, quiescent directory."""

import argparse
import hashlib
import json
import os
import re
import stat
import sys
from pathlib import Path

__version__ = "0.1.0a1"

# Limits apply to the portable relative names, independent of host path limits.
MAX_ENTRIES = 20_000
MAX_PATH = 512
MAX_DEPTH = 32
MAX_RECEIPT = MAX_ENTRIES * (MAX_PATH + 67)
HEX = re.compile(r"[0-9a-f]{64}")
PART = re.compile(r"[-A-Za-z0-9._+@(), =]{1,128}")
DEVICE = re.compile(r"(?:CON|PRN|AUX|NUL|COM[0-9]|LPT[0-9])")


class InventoryError(ValueError):
    """The request is outside the inventory contract."""


def _name(part):
    if (not PART.fullmatch(part) or part[0] == " " or part[-1] in " ."
            or part == "-" or DEVICE.fullmatch(part.split(".", 1)[0].rstrip().upper())):
        raise InventoryError(f"unsupported file name: {part!r}")


def _stat(path):
    st = path.lstat()
    attrs = getattr(st, "st_file_attributes", 0)
    if stat.S_ISLNK(st.st_mode) or (attrs and attrs & stat.FILE_ATTRIBUTE_REPARSE_POINT):
        raise InventoryError(f"links and reparse points are unsupported: {path}")
    return st


def _regular(path):
    st = _stat(path)
    if not stat.S_ISREG(st.st_mode) or st.st_nlink != 1:
        raise InventoryError(f"expected a singly linked regular file: {path}")
    return st


def _stamp(st):
    # On Windows FAT32 the path and handle can disagree about st_ctime_ns
    # for the same file. Use creation time there only where explicitly available.
    extra = getattr(st, "st_birthtime_ns", None) if os.name == "nt" else st.st_ctime_ns
    return st.st_dev, st.st_ino, st.st_size, st.st_mtime_ns, extra


def _tree(root):
    if not stat.S_ISDIR(_stat(root).st_mode):
        raise InventoryError("root must be a directory")
    files = {}
    pending = [(root, "", 0)]
    entries = 0
    while pending:
        directory, prefix, depth = pending.pop()
        seen = set()
        with os.scandir(directory) as stream:
            for item in stream:
                entries += 1
                name = item.name
                _name(name)
                relative = prefix + name
                if entries > MAX_ENTRIES or len(relative) > MAX_PATH or depth >= MAX_DEPTH:
                    raise InventoryError("inventory limit exceeded")
                if name.lower() in seen:
                    raise InventoryError(f"case collision at {relative}")
                seen.add(name.lower())
                path = directory / name
                st = _stat(path)
                if stat.S_ISDIR(st.st_mode):
                    pending.append((path, relative + "/", depth + 1))
                elif stat.S_ISREG(st.st_mode) and st.st_nlink == 1:
                    files[relative] = _stamp(st)
                else:
                    raise InventoryError(f"unsupported directory entry: {relative}")
    return files


def _read(path, stamp, *, receipt=False):
    # Detect ordinary edits. This is not a snapshot or an adversarial filesystem.
    def unchanged(st):
        if _stamp(st) != stamp or st.st_nlink != 1 or not stat.S_ISREG(st.st_mode):
            raise InventoryError(f"file changed while reading: {path}")

    unchanged(_regular(path))
    with path.open("rb") as src:
        opened = os.fstat(src.fileno())
        unchanged(opened)
        if receipt:
            size = opened.st_size
            if size > MAX_RECEIPT:
                raise InventoryError("receipt too large")
            result = src.read(size + 1)
            if len(result) != size:
                raise InventoryError("receipt size changed during read")
        else:
            result = hashlib.file_digest(src, "sha256").hexdigest()
        unchanged(os.fstat(src.fileno()))
    return result


def _inventory(root):
    before = _tree(root)
    if not before:
        raise InventoryError("empty inventory")
    files = {name: _read(root / name, before[name]) for name in sorted(before)}
    if before != _tree(root):
        raise InventoryError("directory changed while reading")
    return files


def _encode(files):
    return "".join(f"{digest} *{name}\n" for name, digest in files.items()).encode("ascii")


def _id(data):
    return hashlib.sha256(data).hexdigest()


def _outside(root, receipt):
    # Resolve the existing parent, never the receipt itself. Caller chooses
    # trusted local locations and is responsible for excluding concurrent writes.
    _name(receipt.name)
    base = root.resolve(strict=True)
    parent = receipt.parent.resolve(strict=True)
    if parent == base or base in parent.parents:
        raise InventoryError("keep receipts outside the inventoried directory")
    return parent / receipt.name


def _root(path):
    if not os.fspath(path):
        raise InventoryError("specify a directory explicitly")
    return Path(path)


def prepare(root, *, receipt=None):
    """Read the tree. Optionally create one external, never-overwritten receipt."""
    root = _root(root)
    target = _outside(root, Path(receipt)) if receipt is not None else None
    files = _inventory(root)
    data = _encode(files)
    if target is not None:
        with target.open("xb") as out:
            out.write(data)
            out.flush()
            os.fsync(out.fileno())
    return {"status": "prepared", "id": _id(data), "files": len(files)}


def _decode(data):
    # Diagnostics only. No name read from a receipt is ever opened.
    if not data.endswith(b"\n") or data.count(b"\n") > MAX_ENTRIES:
        raise InventoryError("empty, unterminated or overlong receipt")
    files = {}
    entries = {}
    prior = ""
    for line in data[:-1].decode("ascii").split("\n"):
        digest, marker, name = line.partition(" *")
        parts = name.split("/")
        if (not HEX.fullmatch(digest) or not marker or name <= prior
                or len(name) > MAX_PATH or len(parts) > MAX_DEPTH):
            raise InventoryError("invalid or out-of-order receipt line")
        prefix = ""
        for part in parts:
            _name(part)
            prefix += part
            role = (prefix, prefix == name)
            if entries.setdefault(prefix.lower(), role) != role:
                raise InventoryError("conflicting receipt paths")
            if len(entries) > MAX_ENTRIES:
                raise InventoryError("too many receipt entries")
            prefix += "/"
        files[name] = digest
        prior = name
    return files


def check(root, *, expect, receipt=None):
    """Compare with a caller-selected inventory ID. A receipt adds diagnostics."""
    if not isinstance(expect, str) or not HEX.fullmatch(expect):
        raise InventoryError("expect a lowercase SHA-256 inventory ID")
    root = _root(root)
    known = None
    if receipt is not None:
        path = _outside(root, Path(receipt))
        data = _read(path, _stamp(_regular(path)), receipt=True)
        if _id(data) != expect:
            return {"status": "receipt_mismatch"}
        known = _decode(data)
    actual = _inventory(root)
    current = _id(_encode(actual))
    result = {"id": current, "files": len(actual)}
    if current == expect:
        return dict(result, status="match")
    result["status"] = "inventory_mismatch"
    if known is not None:
        result.update(
            missing=sorted(known.keys() - actual.keys()),
            extra=sorted(actual.keys() - known.keys()),
            changed=sorted(k for k in known.keys() & actual.keys() if known[k] != actual[k]),
        )
    return result


class _Parser(argparse.ArgumentParser):
    def error(self, message):
        raise InventoryError(message)


class _Once(argparse.Action):
    def __call__(self, parser, namespace, values, option_string=None):
        if getattr(namespace, self.dest) is not None:
            parser.error(f"repeated option: {option_string}")
        setattr(namespace, self.dest, values)


def main(argv=None):
    parser = _Parser(description=__doc__, allow_abbrev=False)
    parser.add_argument("--version", action="version", version=f"Emperor {__version__}")
    commands = parser.add_subparsers(dest="operation", required=True)
    for name, help_text in (("prepare", "measure a directory"), ("check", "compare a directory")):
        action = commands.add_parser(name, help=help_text, allow_abbrev=False)
        action.add_argument("root")
        action.add_argument("--receipt", type=Path, action=_Once, help=(
            "create a new external SHA256SUMS file" if name == "prepare"
            else "also compare a retained external SHA256SUMS file for diagnostics"))
        if name == "check":
            action.add_argument("--expect", required=True, action=_Once,
                                help="independently obtained inventory ID")
    try:
        if sys.version_info < (3, 11):
            raise InventoryError("Python 3.11 or newer is required")
        args = parser.parse_args(argv)
        if args.operation == "prepare":
            result = prepare(args.root, receipt=args.receipt)
        else:
            result = check(args.root, expect=args.expect, receipt=args.receipt)
        code = 0 if result["status"] in ("prepared", "match") else 1
    except (ValueError, OSError, RuntimeError) as exc:
        result = {"status": "error", "message": str(exc)}
        code = 2
    print(json.dumps(result, sort_keys=True, separators=(",", ":")))
    return code


if __name__ == "__main__":
    sys.exit(main())
