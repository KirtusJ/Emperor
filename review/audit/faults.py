#!/usr/bin/env python3
"""Would Emperor's own checks notice a mistake in its receivers? This puts one small fault at a time into a COPY of the
repository and runs `cargo test` there, or another command. usage: python3 -I faults.py COPY [HOW_MANY [COMMAND]]

A number is changed by one, a comparison or a logical operator becomes another, or the refusal behind an `if` is switched
off. Whatever is not noticed is printed. Many of those change nothing that matters: somebody has to look at them."""
import random, re, subprocess, sys
root = sys.argv[1]; many = int(sys.argv[2]) if len(sys.argv) > 2 else 40; command = sys.argv[3] if len(sys.argv) > 3 else 'cargo test --offline --locked'
fold = root + '/languages/x86-64/fold'; files = ['body', 'register', 'envelope', 'lib', 'scatter', 'packed', 'packed/additive', 'grouped']
other = {'==': '!=', '!=': '==', ' || ': ' && ', ' && ': ' || ', ' <= ': ' < ', ' >= ': ' > ', ' < ': ' <= ', ' > ': ' >= ', '..=': '..'}
faults = []
for f in files:
    text = open(f'{fold}/src/{f}.rs').read(); code = re.sub(r'//[^\n]*', lambda m: ' ' * len(m[0]), text.split('#[cfg(test)]')[0])
    for m in re.finditer(r'(?<![\w.])(0x[0-9a-f]+|\d+)(?!\w)', code): v = int(m[1], 16 if m[1][:2] == '0x' else 10) ^ 1; faults.append((f, m.start(), m.end(), hex(v) if m[1][:2] == '0x' else str(v)))
    for old, new in other.items(): faults += [(f, m.start(), m.end(), new) for m in re.finditer(re.escape(old), code)]
    faults += [(f, m.start(), m.start() + 3 + len(m[1]), f'if false && ({m[1]})') for m in re.finditer(r'(?<=[\s(])if (?!let)([^{};]+) \{\s*return', code)]
random.Random(11).shuffle(faults); noticed = 0
assert subprocess.run(command, shell=True, cwd=fold, capture_output=True).returncode == 0, 'the copy fails without a fault'
for f, a, b, new in faults[:many]:
    path = f'{fold}/src/{f}.rs'; text = open(path).read(); open(path, 'w').write(text[:a] + new + text[b:])
    try: ok = subprocess.run('timeout 600 ' + command, shell=True, cwd=fold, capture_output=True).returncode == 0
    finally: open(path, 'w').write(text)
    noticed += not ok
    if ok: print(f'not noticed: {f}.rs:{text.count(chr(10), 0, a) + 1}: {" ".join(text[a:b].split())} -> {" ".join(new.split())}', flush=True)
print(f'{noticed} of {min(many, len(faults))} noticed or refused by the compiler, {len(faults)} are possible')
