# Separate authorization only. Unsigned x < 11 on the same domain.
.text
.globl reading_ok
reading_ok:
    xorl     %eax, %eax
    cmpl     $11, %edi
    setb     %al
    ret
