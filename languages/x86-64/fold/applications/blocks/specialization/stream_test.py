"""Exercise a freshly built, reviewed, fixed-code stream driver as a process."""
from pathlib import Path
from subprocess import run
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from attribution import corpus, delimiters


def test(exe, file=None):
    cases = [b'', b'/', b'/*/', b'/**/', b'/**//**/*', b'/***',
             b'//***/**/x/*/*/', b'x/\x00*\xff/\r\n', bytes(range(256)) * 2]
    n = 0

    def check(blob, size):
        nonlocal n
        result = run([exe] + size, input=blob, capture_output=True, timeout=30)
        count, state = delimiters(blob)
        expected = f'replayed bytes={len(blob)} completed={count} state={state}\n'.encode('ascii')
        if result.returncode or result.stderr or result.stdout != expected:
            raise ValueError((size, len(blob), expected, result))
        n += 1

    for b in cases:
        for size in ([], ['1'], ['2'], ['3'], ['7'], ['65536']):
            check(b, size)
    for size in ('', '0', '-1', '+1', '1.0', '01', '2 ', '65537', '9' * 150):
        result = run([exe, size], input=b'/**/', capture_output=True, timeout=10)
        if result.returncode != 1 or result.stdout or not result.stderr:
            raise ValueError(result)
    if file is not None:
        external = corpus(file)
        for size in (['127'], ['4093'], ['65536']):
            check(external, size)
        print('bytes, (completed, state)', len(external), delimiters(external))
    print('checked', n, 'accepted streams and 9 invalid sizes')


if __name__ == '__main__':
    if len(sys.argv) not in (2, 3):
        raise SystemExit('usage: stream_test.py LOCAL-STREAM [sqlite3.c]')
    test(*sys.argv[1:])
