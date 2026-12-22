"""Small in-memory metadata cases. No input file, loader or native call."""

from struct import pack_into


ENTRY = b"fixture_name"
ALIAS = ENTRY.upper() + b"_TEXT"
NAMES = (ENTRY, ALIAS, ALIAS + b"_END")
PAYLOAD = b"TESTDATA"


def pe():
    """A PE header, one section and three external COFF records."""
    names = b"".join(n + b"\0" for n in NAMES)
    blob = bytearray(330 + len(names))
    blob[:2] = b"MZ"
    pack_into("<I", blob, 60, 64)
    pack_into("<4sHHIIIHH", blob, 64, b"PE\0\0", 0x8664, 1, 0, 272, 3, 112, 0)
    pack_into("<H", blob, 88, 0x20B)
    pack_into("<II", blob, 144, 8192, 256)
    pack_into("<8sIIII", blob, 200, b".text", 16, 4096, 16, 256)
    pack_into("<I", blob, 236, 0x60000020)
    blob[256:264] = PAYLOAD
    pos = 4
    for i, name in enumerate(NAMES):
        pack_into("<IIIhHBB", blob, 272 + 18*i, 0, pos, 8 if i == 2 else 0, 1, 0, 2, 0)
        pos += len(name) + 1
    pack_into("<I", blob, 326, pos)
    blob[330:] = names
    return blob


def elf():
    """One load segment, text, strings and an ELF64 symbol table."""
    blob = bytearray(608)
    pack_into("<16sHHIQQQIHHHHHH", blob, 0, b"\x7fELF\x02\x01\x01", 3, 62, 1,
              0, 64, 352, 0, 64, 56, 1, 64, 4, 0)
    pack_into("<IIQQQQQQ", blob, 64, 1, 5, 128, 4096, 4096, 8, 8, 8)
    blob[128:136] = PAYLOAD
    pos = 1
    for i, name in enumerate(NAMES):
        blob[144+pos:144+pos+len(name)] = name
        pack_into("<IBBHQQ", blob, 280 + 24*i, pos, (18, 17, 16)[i], 2, 1,
                  4104 if i == 2 else 4096, 0 if i == 2 else 8)
        pos += len(name) + 1
    for i, section in enumerate(((1, 6, 4096, 128, 8, 0, 0),
                                 (3, 0, 0, 144, pos, 0, 0),
                                 (2, 0, 0, 256, 96, 2, 24))):
        kind, flags, va, off, size, link, stride = section
        pack_into("<IIQQQQIIQQ", blob, 416 + 64*i, 0, kind, flags, va, off, size, link, 0, 1, stride)
    return blob


def test(check):
    def reject(blob):
        try:
            check(bytes(blob), {ENTRY: PAYLOAD})
        except ValueError:
            return
        raise RuntimeError("accepted invalid metadata")

    for template, changes in [
        (pe(), [
            (0, "B", 0), (60, "I", 0xffffffff), (70, "H", 0xffff), (84, "H", 0),
            (76, "I", 1), (80, "I", 0xffffffff), (216, "I", 17), (220, "I", 1),
            (212, "I", 8192), (236, "I", 0xe0000020), (276, "I", 3), (284, "h", 2),
            (289, "B", 3), (298, "I", 1), (316, "I", 9), (326, "I", 0xffffffff),
            (256, "B", 0), (-1, "B", 1),
        ]),
        (elf(), [
            (40, "Q", 609), (68, "I", 7), (128, "B", 0), (284, "B", 17),
            (285, "B", 0), (286, "H", 4), (288, "Q", 4097), (296, "Q", 7),
            (336, "Q", 4103), (424, "Q", 7), (548, "I", 11), (584, "I", 5),
        ]),
    ]:
        check(bytes(template), {ENTRY: PAYLOAD})
        for n in range(len(template)):
            reject(template[:n])
        for offset, fmt, value in changes:
            altered = template.copy()
            pack_into("<" + fmt, altered, offset, value)
            reject(altered)
        print(len(template), "strict prefixes and", len(changes), "mutations refused")
