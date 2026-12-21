"""Key-table model independent of the monitor instruction listing."""


class Model:
    def __init__(self):
        self.i = self.v = 0
        self.page = bytearray(256)
        self.text = ">"

    def key(self, code):
        c = chr(code)
        if c == "\r":
            self.text += "\r\n"
            return
        if not 32 <= code <= 126:
            return
        self.text += c
        if c in "0123456789ABCDEF":
            self.v = (16 * self.v + int(c, 16)) % 256
        elif c == ":":
            self.i = self.v
        elif c in "./":
            if c == ".":
                self.page[self.i] = self.v
            else:
                self.text += f"{self.page[self.i]:02X} "
            self.i = (self.i + 1) % 256
        elif c == "=":
            self.text += f"{sum(self.page):04X} "
