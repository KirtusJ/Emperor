# Receiver reference for unsigned x <= 10. SysV AMD64, x in EDI.
.text
.globl reading_ok
reading_ok:
    xorl     %eax, %eax
    cmpl     $10, %edi
    setbe    %al
    ret
