/* Comparison target only. The machine contract is an unsigned 32-bit argument. */
_Static_assert(sizeof(unsigned) * __CHAR_BIT__ == 32, "u32 required");
unsigned reading_ok(unsigned x) {
    return x <= 10u;
}
