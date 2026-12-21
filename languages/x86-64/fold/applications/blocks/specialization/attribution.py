"""Recompute the four count controls and check a complete timing grid."""
import csv
import hashlib
from pathlib import Path
from statistics import median
import sys

DIGEST = 'e3f5d6901e7492af4a1fc8c4d745cae84c264942524c3fbfc02b82a5ca8818c8'
ORDERS = ['fcp', 'pcf', 'cfp', 'pfc', 'fpc', 'cpf']
N = 1 << 20


def need(ok, why):
    if not ok:
        raise ValueError(why)


def corpus(source):
    with Path(source).open('rb') as f:
        data = f.read(9282867)
    need(len(data) == 9282866 and hashlib.sha256(data).hexdigest() == DIGEST,
         'use the specified, unmodified sqlite3.c')
    return data


def mixed():
    x = 0x0c0ffee1
    for _ in range(N):
        x = (1664525 * x + 1013904223) % (1 << 32)
        yield b'/*xy'[x >> 30]


def delimiters(buf):
    # Pairs alternate. The next delimiter may only start after the last pair.
    pos = events = 0
    inside = False
    while True:
        pair = b'*/' if inside else b'/*'
        i = buf.find(pair, pos)
        if i == -1:
            return events, 2 * inside + int(pos < len(buf) and buf.endswith(pair[:1]))
        events += inside
        inside = not inside
        pos = i + 2


def report(buf, observations):
    with Path(observations).open(encoding='ascii', newline='') as stream:
        data = list(csv.reader(stream))
    head = 'kind,bytes,events,state,round,order,calls,formula_ns,compact_ns,plain_ns'
    need(len(data) == 49 and data[0] == head.split(','), 'schema')
    controls = [('sparse', (1024, 0)), ('dense', (N // 4, 0)),
                ('mixed', delimiters(bytes(mixed()))), ('sqlite', delimiters(buf))]
    for i, (kind, (events, state)) in enumerate(controls):
        n, calls = (len(buf), 1) if kind == 'sqlite' else (N, 8)
        times = []
        for j, order in enumerate(ORDERS + ORDERS[::-1], 1):
            row = data[12 * i + j]
            need(len(row) == 10 and row[:7] == list(map(str, [kind, n, events, state, j, order, calls])),
                 f'{kind} round {j}')
            triple = tuple(map(int, row[7:]))
            need(min(triple) > 0 and max(triple) < 1 << 64, 'duration')
            times.append(triple)
        print(kind, n, events, state, 'median ns/B (f, c, p)',
              *(f'{median(v) / (n*calls):.3f}' for v in zip(*times)))
        for src, dst in [(1, 0), (1, 2), (0, 2)]:
            rates = [t[src] / t[dst] for t in times]
            print('fcp'[src] + '/' + 'fcp'[dst], f'{median(rates):.3f}',
                  f'[{min(rates):.3f}, {max(rates):.3f}]', sum(r < 1 for r in rates))


if __name__ == '__main__':
    if len(sys.argv) not in (2, 3):
        raise SystemExit('usage: attribution.py sqlite3.c [observations.csv]')
    file = corpus(sys.argv[1])
    if len(sys.argv) == 2:
        print('data match')
    else:
        report(file, sys.argv[2])
