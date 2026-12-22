/* Unchanged source uses a resident table. For a fixed build replace the
   FIXED marker and its false literal with true, and NEXT and EMIT with
   trusted Boolean expressions on old state s and input byte b.
   The worker receives only binary data, never source or code.
   Command 1 carries p, then 512 required and 512 proposed bytes. Index
   s * 256 + b stores next + 2 * event. Reply 0 accepts and 1 refuses.
   Command 2 carries a little-endian u32 length and the suffix. Reply with
   the suffix count as a little-endian u32 and one byte of final state.
   Scanning without admission is a protocol error. EOF ends a complete job. */
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>

#ifdef _WIN32
#include <fcntl.h>
#include <io.h>
#endif

#define LIMIT 1048576u
static const bool fixed = /*FIXED*/ false;
static uint8_t data[LIMIT];
typedef struct { uint32_t count; bool state; } Result;

static Result scan(const uint8_t *table, bool s, const uint8_t *input, size_t n) {
    uint32_t count = 0;
    for (size_t i = 0; i < n; ++i) {
        uint8_t b = input[i];
        bool next, emit;
        if (fixed) {
            next = /*NEXT*/ false;
            emit = /*EMIT*/ false;
        } else {
            uint8_t cell = table[256u * s + b];
            next = (cell & 1) != 0;
            emit = (cell & 2) != 0;
        }
        count += emit;
        s = next;
    }
    return (Result){count, s};
}

static bool accept(uint8_t prefix, const uint8_t *required, const uint8_t *proposed) {
    /* The incumbent consumes the prefix from reset with no event and reaches 1. */
    bool valid = required[prefix] == 1;
    for (unsigned i = 0; i < 512; ++i) {
        uint8_t b = (uint8_t)i;
        Result r = scan(proposed, i >= 256, &b, 1);
        uint8_t expected = required[i];
        valid &= expected <= 3 && proposed[i] <= 3 && expected == proposed[i];
        valid &= r.count == (uint32_t)(expected >> 1) && r.state == (expected & 1);
    }
    return valid;
}

int main(void) {
#ifdef _WIN32
    if (_setmode(_fileno(stdin), _O_BINARY) < 0 ||
        _setmode(_fileno(stdout), _O_BINARY) < 0) return 1;
#endif
    uint8_t proposed[512];
    bool ready = false;
    for (;;) {
        int cmd = fgetc(stdin);
        if (cmd == EOF) return ferror(stdin) ? 1 : 0;
        if (cmd == 1) {
            int prefix = fgetc(stdin);
            uint8_t required[512];
            if (prefix == EOF ||
                fread(required, 1, sizeof required, stdin) != sizeof required ||
                fread(proposed, 1, sizeof proposed, stdin) != sizeof proposed) return 1;
            /* A refusal revokes the preceding round's permission to scan. */
            ready = accept((uint8_t)prefix, required, proposed);
            if (fputc(ready ? 0 : 1, stdout) == EOF) return 1;
        } else if (cmd == 2 && ready) {
            uint8_t h[4];
            if (fread(h, 1, sizeof h, stdin) != sizeof h) return 1;
            uint32_t n = (uint32_t)h[0] | (uint32_t)h[1] << 8 |
                         (uint32_t)h[2] << 16 | (uint32_t)h[3] << 24;
            if (n > LIMIT || fread(data, 1, n, stdin) != n) return 1;
            /* Each query branches from the same one-byte prefix. */
            Result r = scan(proposed, true, data, n);
            uint8_t reply[5] = {(uint8_t)r.count, (uint8_t)(r.count >> 8),
                                (uint8_t)(r.count >> 16), (uint8_t)(r.count >> 24),
                                r.state};
            if (fwrite(reply, 1, sizeof reply, stdout) != sizeof reply) return 1;
        } else {
            return 1;
        }
        if (fflush(stdout) == EOF) return 1;
    }
}
