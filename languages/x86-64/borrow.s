.text
.globl reading_ok
reading_ok:
    cmpl $11, %edi
    sbbl %eax, %eax
    negl %eax
    ret
