/* Literal dense table reference. Called with an expanded, checked table and
   each input byte in [0,255]. The bounded length fits in an unsigned int. */
typedef unsigned char byte;
typedef unsigned int  word;
typedef unsigned long long result;
_Static_assert(sizeof(word)==4 && sizeof(result)==8 && sizeof(unsigned short)==2, "width");
result dense_c(byte seed, const unsigned short *rows, const byte *p, word n) {
    word q = seed, count = 0;
    for (word i=0; i<n; ++i) {
        word pair = rows[256*q + p[i]];
        q = pair & 255;
        count += pair >> 8;
    }
    return ((result)q << 32) | count;
}
