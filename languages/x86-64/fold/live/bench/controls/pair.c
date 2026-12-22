/* One persistent adjacent-pair counter. State is explicit in every request. */
#include <stdint.h>
#include <stdio.h>

#ifdef _WIN32
#include <fcntl.h>
#include <io.h>
#endif

#define LIMIT 1048576u
static const unsigned pair[2] = {/*PAIR*/ 256, 256};
static uint8_t data[LIMIT];

static uint32_t count(const uint8_t *p, size_t n, uint8_t a, uint8_t b,
                      uint8_t *state) {
    if (!n) return 0;
    uint32_t hits = *state & (p[0] == b);
    for (size_t i = 1; i < n; ++i) {
        hits += (p[i - 1] == a) & (p[i] == b);
    }
    *state = (p[n - 1] == a);
    return hits;
}

int main(void) {
#ifdef _WIN32
    /* Keep LF, CR, and control-Z intact on the Windows C runtime. */
    if (_setmode(_fileno(stdin), _O_BINARY) < 0 ||
        _setmode(_fileno(stdout), _O_BINARY) < 0) return 1;
#endif
    for (;;) {
        uint8_t h[7];
        size_t got = fread(h, 1, sizeof h, stdin);
        if (!got && feof(stdin) && !ferror(stdin)) return 0;
        if (got != sizeof h) return 1;
        uint8_t a = h[0], b = h[1], state = h[2];
        uint32_t len = (uint32_t)h[3] | (uint32_t)h[4] << 8 |
                       (uint32_t)h[5] << 16 | (uint32_t)h[6] << 24;
        if (state > 1 || len > LIMIT) return 1;
        if (pair[0] != 256 || pair[1] != 256) {
            if (a != pair[0] || b != pair[1]) return 1;
            a = (uint8_t)pair[0];
            b = (uint8_t)pair[1];
        }
        if (fread(data, 1, len, stdin) != len) return 1;
        uint32_t hits = count(data, len, a, b, &state);
        uint8_t out[5] = {(uint8_t)hits, (uint8_t)(hits >> 8),
                          (uint8_t)(hits >> 16), (uint8_t)(hits >> 24), state};
        if (fwrite(out, 1, sizeof out, stdout) != sizeof out ||
            fflush(stdout) == EOF) return 1;
    }
}
