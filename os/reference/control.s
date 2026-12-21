# Diagnostic control only. Wait for the same keystrokes, echo and simulate
# an all-zero display. No stores to the data page or user-selected addresses.
.code16
.text
    xorw %ax,%ax
    movw %ax,%ds
    movw %ax,%ss
    movw $0x7c00,%sp
    sti
    movb $62,%al
    callw show
next:
    xorb %ah,%ah
    int $0x16
    callw show
    cmpb $61,%al
    je sum_zero
    cmpb $47,%al
    jne next
    jmp byte_zero
sum_zero:
    movb $48,%al
    callw show
    callw show
byte_zero:
    movb $48,%al
    callw show
    callw show
    movb $32,%al
    callw show
    jmp next
show:
    pushw %ax
    movb $14,%ah
    movw $7,%bx
    int $0x10
    popw %ax
    retw
    .org 510,0
    .byte 0x55,0xaa
