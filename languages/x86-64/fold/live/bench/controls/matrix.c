/* Persistent four-row first-fault control. See Matrix.md for the wire format. */
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>

#ifdef _WIN32
#include <fcntl.h>
#include <io.h>
#endif

#define LIMIT 1048576u
enum { FAULT = 4 };
static const uint8_t fixed[] = {/*MATRIX*/ 255};
_Static_assert(sizeof fixed == 1 || sizeof fixed == 16, "invalid matrix size");
static uint8_t data[LIMIT];

typedef struct { uint16_t row[4 * 256]; } Dense;
typedef struct { uint8_t event, state; } Result;

/* The optimizer can fold all sixteen literals into one word. */
static uint64_t packed(void) {
    uint64_t word = 0;
    for (size_t i = 0; i < sizeof fixed; ++i)
        word |= (uint64_t)fixed[i] << (4 * i);
    return word;
}

static Result scan(const Dense *table, uint8_t initial, const uint8_t *p, size_t n) {
    if (initial == FAULT) return (Result){0, FAULT};
    if (sizeof fixed == 16) {
        uint64_t word = packed();
        uint8_t state = initial;
        for (size_t i = 0; i < n; ++i) {
            if (p[i] >= 4) return (Result){1, FAULT};
            state = (word >> (16 * state + 4 * p[i])) & 15;
            if (state == FAULT) return (Result){1, FAULT};
        }
        return (Result){0, state};
    }

    /* Each entry already contains the next row offset. */
    unsigned row = (unsigned)initial << 8;
    for (size_t i = 0; i < n; ++i) {
        row = table->row[row | p[i]];
        if (row == 4 * 256) return (Result){1, FAULT};
    }
    return (Result){0, (uint8_t)(row >> 8)};
}

static bool admit(Dense *active, const uint8_t *required, const uint8_t *proposal) {
    for (unsigned i = 0; i < 16; ++i) {
        if (required[i] > FAULT || proposal[i] > FAULT) return false;
    }
    if (sizeof fixed == 16 && memcmp(fixed, proposal, 16)) return false;

    Dense candidate = {0};
    if (sizeof fixed != 16) {
        for (unsigned i = 0; i < 4 * 256; ++i) {
            unsigned x = i % 256;
            unsigned next = x < 4 ? proposal[(i / 256) * 4 + x] : FAULT;
            candidate.row[i] = (uint16_t)(next << 8);
        }
    }
    bool valid = true;
    for (unsigned s = 0; s <= FAULT; ++s) {
        for (unsigned x = 0; x < 256; ++x) {
            uint8_t byte = (uint8_t)x;
            uint8_t next = s < FAULT && x < 4 ? required[s * 4 + x] : FAULT;
            uint8_t event = s != FAULT && next == FAULT;
            Result r = scan(&candidate, (uint8_t)s, &byte, 1);
            valid &= r.state == next && r.event == event;
        }
    }
    if (valid) *active = candidate;
    return valid;
}

int main(void) {
#ifdef _WIN32
    if (_setmode(_fileno(stdin), _O_BINARY) < 0 ||
        _setmode(_fileno(stdout), _O_BINARY) < 0) return 1;
#endif
    Dense active;
    bool ready = false;
    for (;;) {
        int cmd = fgetc(stdin);
        if (cmd == EOF) return ferror(stdin) ? 1 : 0;
        if (cmd == 1) {
            uint8_t frame[32];
            if (fread(frame, 1, sizeof frame, stdin) != sizeof frame) return 1;
            bool accepted = admit(&active, frame, frame + 16);
            if (accepted) ready = true;
            if (fputc(accepted ? 0 : 1, stdout) == EOF) return 1;
        } else if (cmd == 2 && ready) {
            uint8_t h[5];
            if (fread(h, 1, sizeof h, stdin) != sizeof h) return 1;
            uint32_t n = (uint32_t)h[1] | (uint32_t)h[2] << 8 |
                         (uint32_t)h[3] << 16 | (uint32_t)h[4] << 24;
            if (h[0] > FAULT || n > LIMIT) return 1;
            if (fread(data, 1, n, stdin) != n) return 1;
            Result r = scan(&active, h[0], data, n);
            uint8_t reply[5] = {r.event, 0, 0, 0, r.state};
            if (fwrite(reply, 1, sizeof reply, stdout) != sizeof reply) return 1;
        } else {
            return 1;
        }
        if (fflush(stdout) == EOF) return 1;
    }
}
