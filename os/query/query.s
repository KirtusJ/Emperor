# Shared listing for the 16-bit query experiment.
# Label names are local. Addresses are offsets in segment zero.
.intel_syntax noprefix
.code16
.text
.global _start
_start:
    xor ax, ax
    mov ds, ax
    mov ss, ax
    mov sp, 0x7c00
    sti
    mov bx, 0x7e00
clear:
    mov byte ptr [bx], 0
    inc bl
    jnz clear
    xor dx, dx
    mov al, '>'
    .att_syntax prefix
    callw output
    .intel_syntax noprefix
read_key:
    xor ah, ah
    int 0x16
    cmp al, 13
    jne printable
    .att_syntax prefix
    callw output
    .intel_syntax noprefix
    mov al, 10
    .att_syntax prefix
    callw output
    .intel_syntax noprefix
    jmp read_key
printable:
    cmp al, 32
    jb read_key
    cmp al, 126
    ja read_key
    .att_syntax prefix
    callw output
    .intel_syntax noprefix
    cmp al, ':'
    jne try_write
    mov dh, dl
    jmp read_key
try_write:
    cmp al, '.'
    jne try_read
    mov bl, dh
    mov bh, 0x7e
    mov [bx], dl
    inc dh
    jmp read_key
try_read:
    cmp al, '/'
    jne try_query
    mov bl, dh
    mov bh, 0x7e
    mov al, [bx]
    inc dh
    .att_syntax prefix
    callw print_byte
    .intel_syntax noprefix
tail:
    mov al, ' '
    .att_syntax prefix
    callw output
    .intel_syntax noprefix
    jmp read_key
try_query:
    cmp al, '?'
    jne try_total
    mov al, dh
    .att_syntax prefix
    callw print_byte
    .intel_syntax noprefix
    mov al, dl
    .att_syntax prefix
    callw print_byte
    .intel_syntax noprefix
    jmp tail
try_total:
    cmp al, '='
    je total
    sub al, '0'
    cmp al, 9
    jbe digit
    sub al, 7
    cmp al, 10
    jb read_key
    cmp al, 15
    ja read_key
digit:
    mov cl, 4
    shl dl, cl
    or dl, al
    jmp read_key
total:
    mov bx, 0x7e00
    xor si, si
sum_cell:
    mov al, [bx]
    xor ah, ah
    add si, ax
    inc bl
    jnz sum_cell
    mov ax, si
    push ax
    mov al, ah
    .att_syntax prefix
    callw print_byte
    .intel_syntax noprefix
    pop ax
    .att_syntax prefix
    callw print_byte
    .intel_syntax noprefix
    jmp tail
print_byte:
    push ax
    mov cl, 4
    shr al, cl
    .att_syntax prefix
    callw print_digit
    .intel_syntax noprefix
    pop ax
print_digit:
    and al, 15
    cmp al, 10
    sbb al, 0x69
    das
output:
    push ax
    mov ah, 0x0e
    mov bx, 7
    int 0x10
    pop ax
    .att_syntax prefix
    retw
code_end:
    .org 510, 0
    .byte 0x55, 0xaa
