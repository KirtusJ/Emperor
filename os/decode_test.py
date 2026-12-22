"""Static decoder controls. No altered input is executed or staged."""
from capstone import Cs, CS_ARCH_X86, CS_MODE_16
from decode import audit, page_byte
from receipt import require, sector


def controls():
    image = sector()
    require(len(audit(image)) == 89, "reference instruction count")

    def reject(at, replacement, reason):
        data = image[:at] + replacement + image[at + len(replacement):]
        try:
            audit(data)
        except ValueError as exc:
            require(str(exc) == reason, (replacement.hex(), str(exc)))
            return
        raise RuntimeError(("altered instruction accepted", at, replacement.hex()))

    for at in range(10):
        reject(at, bytes([image[at] ^ 1]), "unexpected startup")
    # Replace the three-byte store with a prefixed two-byte instruction.
    # Keeping all later boundaries intact isolates the local prefix test.
    for prefix in bytes.fromhex("26 2e 36 3e 64 65 66 67 f2 f3"):
        reject(0x0d, bytes([prefix]) + image[0x48:0x4a], "legacy prefix")
    reject(0x0d, bytes.fromhex("f0 00 17"), "legacy prefix")
    reject(0x48, bytes.fromhex("8e d8"), "segment write")
    reject(0x48, bytes.fromhex("89 17"), "unexpected explicit address")
    reject(0x48, bytes.fromhex("88 14"), "unexpected explicit address")
    reject(0x48, image[0x56:0x58], "unexpected page access sites")
    # Exercise the operand detail independently of the earlier prefix check.
    decoder = Cs(CS_ARCH_X86, CS_MODE_16)
    decoder.detail = True
    load, = decoder.disasm(b"\x26" + image[0x56:0x58], 0)
    require(not page_byte(load, load.operands[1]), "segment override in load detail")
    print("refused 10 startup changes, 11 legacy prefixes and 5 operand changes")


if __name__ == "__main__":
    controls()
