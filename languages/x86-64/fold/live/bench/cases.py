"""Fixed development tasks. The model never receives a path, compiler flag or oracle."""

import hashlib
import json
from struct import pack

BACKENDS = ("emperor", "rust_data", "c_data", "rust_edit", "c_edit")
NAMES = ("latches", "depth", "ring", "register", "queue")
RULES = (
    "State q holds two bits. Command 0 keeps q. Command 1 sets the low bit, "
    "faulting if already set. Command 2 sets the high bit, faulting if already "
    "set. Command 3 clears both bits but faults on zero.",
    "State q is a depth. Command 0 pushes one unless full (3), then faults. "
    "Command 1 pops one unless empty (0), then faults. Command 2 keeps q. "
    "Command 3 checks for empty, keeping zero and faulting otherwise.",
    "State q is a position. Command 0 advances one modulo four. Command 1 "
    "backs up one modulo four. Command 2 toggles the high bit. Command 3 "
    "keeps an even position and faults at an odd one.",
    "Command 0 keeps q. Command 1 gives (2*q+1) modulo four. Command 2 "
    "gives 3-q unless q is one, when it faults. Command 3 resets three "
    "to zero and faults on every other state.",
    "State q is a queue length. Command 0 swaps empty and full, faulting "
    "on a partial queue. Command 1 adds two items, saturating at 3. "
    "Command 2 replaces q by one when q is less than two and faults "
    "otherwise. Command 3 takes one, faulting on empty.",
)
# Hand-written logical references, independently cross-checked below.
REFERENCES = (
    "0124 1430 2340 3440",
    "1400 2014 3124 4234",
    "1320 2034 3102 0214",
    "0134 1344 2114 3300",
    "3214 4310 4341 0342",
)


def rule(task, q, x):
    if q == 4 or x >= 4:
        return 4
    if task == 0:
        return (q, q + 1 if not q & 1 else 4, q + 2 if q < 2 else 4, 0 if q else 4)[x]
    if task == 1:
        return (q + 1, q - 1 if q else 4, q, 4 if q else 0)[x]
    if task == 2:
        return ((q + 1) % 4, (q - 1) % 4, q ^ 2, 4 if q & 1 else q)[x]
    if task == 3:
        return (q, (2 * q + 1) % 4, 4 if q == 1 else 3 - q, 0 if q == 3 else 4)[x]
    if task == 4:
        return (3 - q if q in (0, 3) else 4, min(3, q + 2), 1 if q < 2 else 4, q - 1 if q else 4)[x]
    raise ValueError(task)


class Task:
    def __init__(self, block, task):
        self.name = NAMES[task] + ("-recoded" if block else "")
        self.task = task
        # Logical state -> wire value. Fault remains 4. Wire column -> command.
        self.labels = (0, 2, 3, 1, 4) if block else (0, 1, 2, 3, 4)
        self.columns = (2, 0, 3, 1) if block else (0, 1, 2, 3)
        ref = bytes(map(int, REFERENCES[task].replace(" ", "")))
        if ref != bytes(rule(task, q, x) for q in range(4) for x in range(4)):
            raise ValueError("literal disagrees with rule " + self.name)
        self.want = bytes(self.labels[ref[4 * self.labels.index(row) + cmd]]
                          for row in range(4) for cmd in self.columns)
        self.bad = bytearray(self.want)
        self.bad[task * 3] = (self.bad[task * 3] + 1) % 5
        self.bad = bytes(self.bad)
        # Hold back a mix of legal and faulting input, plus an empty request.
        # Only the requirement and initial state can determine the expected reply.
        self.queries = []
        for seed, body in [
            (1, b"\x00\x03"), (0, b""), (2, b"\x01\x02\x00"),
            (3, b"\x03\x02\x03\x01"), (4, b"\x00\x00\xfe"),
            (0, bytes((j * 5 + j // 3) % 4 for j in range(64))),
            (0, bytes([self.columns.index(0)]) * 4095 + b"\xff"),
        ]:
            q = self.labels.index(seed)
            for x in body:
                q = rule(task, q, self.columns[x] if x < 4 else 4)
            expect = pack("<IB", int(q == 4 and seed != 4), self.labels[q])
            self.queries.append((pack("<BBI", 2, seed, len(body)) + body, expect))

    def prompt(self, feedback=""):
        return (
            "Implement a first-fault monitor by supplying its 16 next-state entries. "
            "Logical q and the logical commands are each 0,1,2,3. Fault has code 4. "
            + RULES[self.task] +
            f" Logical states 0,1,2,3 have wire codes {list(self.labels[:4])}, respectively. "
            f"Input bytes 0,1,2,3 stand for commands {list(self.columns)}, respectively. "
            "Give rows in ascending wire state order, columns in ascending input byte order. "
            "Each entry is the next WIRE state code or 4 on fault. The runtime already "
            "handles bytes above 3, the absorbing state and counting the first fault. "
            "Return only one flat JSON array of 16 integers in 0..4. No prose or code blocks."
            + feedback
        )

    def reply(self, proposal):
        if proposal is None:
            return " The last response failed the format check. Return only the specified JSON."
        if proposal == self.want:
            return ""
        i = next(i for i in range(16) if proposal[i] != self.want[i])
        return (f" Your previous proposal {list(proposal)} failed. At wire state {i // 4}, "
                f"byte {i % 4}, expected {self.want[i]} but got {proposal[i]}. "
                "Recheck all entries and return the entire corrected array.")


def parse(raw):
    if type(raw) is not str or len(raw) > 512:
        return None
    try:
        cells = json.loads(raw)
    except (ValueError, RecursionError):
        return None
    if type(cells) is not list or len(cells) != 16:
        return None
    if any(type(x) is not int or not 0 <= x <= 4 for x in cells):
        return None
    return bytes(cells)


def digest(prompt):
    return hashlib.sha256(prompt.encode("utf8")).hexdigest()


def schedule():
    # Orthogonal squares of order 5, with the second square visited in reverse.
    for block in range(2):
        for pos in range(25):
            row, col = divmod(24 - pos if block else pos, 5)
            b = (row + col + 2 * block) % 5
            i = (row + 2 * col) % 5
            yield Task(block, i), BACKENDS[b]
