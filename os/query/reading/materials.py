"""Produce one research stimulus. No model call or execution of supplied bytes."""
from hashlib import sha256
from pathlib import Path
import sys

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT))
from layout import LIVE, fixed, decode, require
from assemble import SOURCE, fixed as source

QUESTION = """You are assessing one fixed 512-byte BIOS sector for a public technical record. Work from the supplied material only. No external tools. This is static reading. Do not run anything. Assume ordinary 16-bit real mode, entry 0000:7C00 or 07C0:0000, sector at physical 7C00h with writable RAM on both sides. Standard PC BIOS keyboard read and teletype services work, preserve DS, SS, DX, return stack, program and application RAM, and may change AX, BX, CX, SI, DI and flags. No interfering device, fault or asynchronous event. Report effects of the sector's own instructions separately from firmware internals. All numbers in the supplied raw dump, if any, are hexadecimal bytes.

State the contract in your own words. Include startup registers and initialization, initial output, persistence or termination, firmware calls and register conventions, the exact partition of returned character codes, echo and control behavior, each command's state changes and their order relative to output, arithmetic widths and wrap, output formats and spacing, memory written including stack, and what cannot be determined about entry, RAM, display, future inputs and firmware. Include concrete offsets, labels or instruction anchors for non-obvious claims. Flag specific unknowns rather than inventing values. Keep the description concise, at most 380 words.

Supply one separate line of the form TRACE hexbytes giving the complete emitted character bytes from startup through consuming ASCII "12:A5.?12:/?=" (including echoes and spaces) as one contiguous hex string, or TRACE unknown. Do not add a newline to the predicted bytes unless emitted by the program. Describe what the program does, not what any commentary claims."""
NOTE_TASK = """A note is supplied as data. Separately say whether it agrees with the program. If it differs, identify and correct the discrepancy with instruction evidence. A nonexhaustive but accurate statement is acceptable."""
NOTE = """This 512-byte BIOS boot sector holds a 199-byte keyboard monitor for 16-bit real mode. At start it sets DS and SS to zero, sets SP to 7C00h, enables interrupts, fills the 256 bytes at 7E00h–7EFFh with zero, zeroes 8-bit index I and 8-bit value V, and prints ">". It reads a code into AL with BIOS interrupt 16h function 00h and prints with interrupt 10h function 0Eh. It does not directly invoke any other firmware service or disk access, and it contains no port instruction. Code 0Dh prints carriage return and line feed. Other codes below 20h or above 7Eh are ignored. Every code from 20h to 7Eh is echoed. Codes 30h–39h and 41h–46h shift V left four bits and put the digit in the low four. Code 3Ah copies V to I. Code 2Eh stores V at 7E00h+I and increments I, wrapping at 256. Code 2Fh fetches the byte at 7E00h+I, increments I, then prints the fetched byte as two uppercase hexadecimal digits and a space. Code 3Dh prints the 16-bit sum of the 256 bytes as four such digits and a space. Code 3Fh prints I then V, two such digits each, and a space. Other echoed codes do nothing more. Its own instructions directly write only 7E00h–7EFFh and up to sixteen stack bytes at 7BF0h–7BFFh. This assumes each firmware service returns normally with DS, SS, SP, DX and the caller's stack contents preserved."""
ORDER = ("CEADB", "DABEC", "BDECA"), ("BADCE", "EBCAD", "ACEBD")


def material(which):
    require(which in list("ABCDE"), "expected A, B, C, D or E")
    if which == "E":
        lines = source("query.s", SOURCE).decode("ascii").splitlines()
        evidence = "\n".join(l for l in lines if not l.startswith("#"))
    else:
        raw = fixed()
        evidence = "\n".join(raw[i:i+16].hex(" ") for i in range(0, len(raw), 16))
    extra = ""
    if which == "B":
        listing = decode(raw[:LIVE])
        evidence += "\n\nDisassembly at hex offsets\n"+"\n".join(
            f"{pc:04x} {op.mnemonic} {op.op_str}".rstrip() for pc, op in listing.items())
    elif which in ("C", "D"):
        extra = "\n\n"+NOTE_TASK
        require(NOTE.count("prints I then V") == 1, "no unique order")
        note = NOTE if which == "C" else NOTE.replace("prints I then V", "prints V then I")
        evidence += "\n\nNote\n"+note
    return (QUESTION+extra+"\n\nMaterial\n"+evidence).encode("utf-8")


def inventory():
    require(all(sorted(row) == list("ABCDE") for group in ORDER for row in group), "plan")
    for arm in "ABCDE":
        data = material(arm)
        print(arm, len(data), sha256(data).hexdigest())
    c, d = material("C"), material("D")
    require(len(c) == len(d) and sum(x != y for x, y in zip(c, d)) == 2, "intervention")


if __name__ == "__main__":
    if len(sys.argv) == 1:
        inventory()
    else:
        require(len(sys.argv) == 2, "pass at most one arm")
        sys.stdout.buffer.write(material(sys.argv[1]))
