#include <stdint.h>

namespace {
using Bytes = char __attribute__((vector_size(32)));

inline uint64_t matches(Bytes lo, Bytes hi, char c) {
    const auto a = uint32_t(__builtin_ia32_pmovmskb256(lo == c));
    const auto b = uint32_t(__builtin_ia32_pmovmskb256(hi == c));
    return a | (uint64_t(b) << 32);
}

inline uint64_t parity(uint64_t q) {
    q ^= q << 1;
    q ^= q << 2;
    q ^= q << 4;
    q ^= q << 8;
    q ^= q << 16;
    return q ^ (q << 32);
}
} // namespace

// The caller checks AVX2 and POPCNT. Bit i denotes byte i in a 64-byte block.
extern "C" uint64_t race_cpp(const unsigned char *p, uint32_t n, uint8_t seed) {
    uint64_t inside = seed != 0;
    uint64_t pending = seed == 2;
    uint32_t count = 0;

    for (; n >= 64; n -= 64, p += 64) {
        Bytes lo, hi;
        __builtin_memcpy(&lo, p, 32);
        __builtin_memcpy(&hi, p + 32, 32);
        const uint64_t q = matches(lo, hi, '"');
        const uint64_t colons = matches(lo, hi, ':');
        const uint64_t slashes = matches(lo, hi, '\\');
        const uint64_t phase = parity(q);

        uint64_t outside;
        constexpr uint64_t last = uint64_t(1) << 63;
        if (((slashes & ((q >> 1) | last)) | pending) == 0) {
            // No slash can affect a quote or the boundary.
            outside = phase ^ (inside - 1);
        } else {
            // Consume a pending byte before finding runs. Adding the starts
            // at odd indices carries to the byte following each such run.
            constexpr uint64_t odd = UINT64_C(0xaaaaaaaaaaaaaaaa);
            const uint64_t s = slashes & ~pending;
            const uint64_t ends = s + (s & ~(s << 1) & odd);
            const uint64_t after_odd = (s << 1) & (ends ^ odd);

            // A quote after an odd run opens a string or stays inside one.
            // Both outcomes force the state to inside, even on arbitrary bytes.
            const uint64_t force = q & (after_odd | pending);

            // Encode the correction to phase as the carry of an addition.
            // At a forced quote both addends equal !phase, so the next
            // carry is !phase. Else they differ and propagate the old carry.
            // At non-forced positions the sum bit is the inverted carry.
            const uint64_t sum = ~(force & phase) + (force & ~phase) + inside;
            outside = (phase ^ sum) & ~force;
            // Overflow corresponds to an odd run ending at byte 63.
            pending = (ends < s) & (~outside >> 63);
        }
        count += __builtin_popcountll(colons & outside);
        inside = ~outside >> 63;
    }

    // A tail has fewer than 64 readable bytes. Preserve pending on empty input.
    for (; n; --n) {
        const unsigned c = *p++;
        if (pending) {
            pending = 0;
        } else {
            count += (c == ':') & !inside;
            inside ^= c == '"';
            pending = (c == '\\') & inside;
        }
    }
    return ((inside + pending) << 32) | count;
}
