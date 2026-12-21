"""Separate transcription from the key table alone. No implementation source supplied."""
class Oracle:
    def __init__(self):
        self.page = bytearray(256)
        self.i = 0
        self.v = 0
        self.text = ">"

    def key(self, code):
        if code == 13:
            self.text += "\r\n"
            return
        if not 32 <= code <= 126:
            return

        c = chr(code)
        self.text += c

        if c in "0123456789ABCDEF":
            self.v = ((self.v << 4) | int(c, 16)) & 0xFF
        elif c == ":":
            self.i = self.v
        elif c == ".":
            self.page[self.i] = self.v
            self.i = (self.i + 1) & 0xFF
        elif c == "/":
            self.text += f"{self.page[self.i]:02X} "
            self.i = (self.i + 1) & 0xFF
        elif c == "=":
            self.text += f"{sum(self.page):04X} "
