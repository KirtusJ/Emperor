#include <stdint.h>

/* 0 outside, 1 inside, 2 inside with the next byte escaped. */
uint64_t race_c(const unsigned char *p, uint32_t n, uint8_t seed) {
    if (n == 0)
        return (uint64_t)seed << 32;

    const unsigned char *end = p + n;
    uint32_t count = 0;
    unsigned inside = seed != 0;
    p += seed == 2;

    while (p != end) {
        unsigned c = *p++;
        count += (c == ':') & !inside;
        inside ^= c == '"';
        if (c == '\\' && inside) {
            if (p == end)
                return (UINT64_C(2) << 32) | count;
            ++p;
        }
    }
    return ((uint64_t)inside << 32) | count;
}
