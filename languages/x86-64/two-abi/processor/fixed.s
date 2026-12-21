# Test harness only, Windows x64. The only argument is a private Frame in RCX.
# Spill eight nonvolatiles and reserve a 16-byte aligned call site. Low 32
# bytes are the leaf's four home slots. Higher slots hold private bookkeeping.
.text
.macro observe id
.p2align 4
.globl observation_\id
.seh_proc observation_\id
observation_\id:
    push rbx
    .seh_pushreg rbx
    push rbp
    .seh_pushreg rbp
    push rsi
    .seh_pushreg rsi
    push rdi
    .seh_pushreg rdi
    push r12
    .seh_pushreg r12
    push r13
    .seh_pushreg r13
    push r14
    .seh_pushreg r14
    push r15
    .seh_pushreg r15
    sub rsp, 72
    .seh_stackalloc 72
    .seh_endprologue

    mov [rsp + 32], rcx
    mov rax, 0xa5a5a5a5a5a5a5a5
    mov [rsp], rax
    mov [rsp + 8], rax
    mov [rsp + 16], rax
    mov [rsp + 24], rax
    mov [rsp + 40], rax
    lea rax, [rip + 3f]
    mov [rcx + 240], rax
    mov [rcx + 256], rsp
    mov rax, [rcx]
    mov rdx, [rcx + 16]
    mov rbx, [rcx + 24]
    mov rbp, [rcx + 32]
    mov rsi, [rcx + 40]
    mov rdi, [rcx + 48]
    mov r8,  [rcx + 56]
    mov r9,  [rcx + 64]
    mov r10, [rcx + 72]
    mov r11, [rcx + 80]
    mov r12, [rcx + 88]
    mov r13, [rcx + 96]
    mov r14, [rcx + 104]
    mov r15, [rcx + 112]
    mov rcx, [rcx + 8]
    cmp rax, 1
.globl direct_call_\id
direct_call_\id:
    call arithmetic_\id
.globl continuation_\id
continuation_\id:
    mov [rsp + 40], rax
    lea rax, [rip + 0]
3:
    mov [rsp + 48], rax
    mov rax, [rsp + 32]
    mov [rax + 128], rcx
    mov [rax + 136], rdx
    mov [rax + 144], rbx
    mov [rax + 152], rbp
    mov [rax + 160], rsi
    mov [rax + 168], rdi
    mov [rax + 176], r8
    mov [rax + 184], r9
    mov [rax + 192], r10
    mov [rax + 200], r11
    mov [rax + 208], r12
    mov [rax + 216], r13
    mov [rax + 224], r14
    mov [rax + 232], r15
    mov r10, [rsp + 40]
    mov [rax + 120], r10
    mov r10, [rsp + 48]
    mov [rax + 248], r10
    mov [rax + 264], rsp
    mov r10, [rsp]
    mov [rax + 272], r10
    mov r10, [rsp + 8]
    mov [rax + 280], r10
    mov r10, [rsp + 16]
    mov [rax + 288], r10
    mov r10, [rsp + 24]
    mov [rax + 296], r10

    add rsp, 72
    pop r15
    pop r14
    pop r13
    pop r12
    pop rdi
    pop rsi
    pop rbp
    pop rbx
    ret
.seh_endproc

.globl arithmetic_\id
arithmetic_\id:
.endm

# Every call is direct. These are the complete leaf bodies. The test never
# reads program bytes from outside the linked image or changes code.
observe W01
    xor eax, eax
    cmp edi, 11
    setb al
    ret
observe W02
    xor eax, eax
    cmp ecx, 11
    setb al
    ret
observe W03
    xor eax, eax
    cmp edi, 10
    setbe al
    ret
observe W04
    xor eax, eax
    cmp ecx, 10
    setbe al
    ret
observe W05
    cmp edi, 11
    sbb eax, eax
    neg eax
    ret
observe W06
    cmp ecx, 11
    sbb eax, eax
    neg eax
    ret
observe W07
    xor eax, eax
    .byte 0x81, 0xff
    .long 10
    setbe al
    ret
observe W08
    xor eax, eax
    .byte 0x81, 0xf9
    .long 10
    setbe al
    ret
observe W09
    cmp edi, 11
    sbb eax, eax
    and eax, 1
    ret
observe W10
    mov eax, 10
    cmp eax, ecx
    setae al
    ret
observe W11
    xor eax, eax
    cmp edi, 10
    setb al
    ret
observe W12
    xor eax, eax
    cmp ecx, 10
    setle al
    ret
observe W13
    cmp edi, 11
    setb al
    ret
observe W14
    xor eax, eax
    cmp rcx, 10
    setbe al
    ret
observe W15
    cmp edi, 11
    sbb eax, eax
    ret
observe W16
    xor edx, edx
    xor eax, eax
    cmp ecx, 10
    setbe al
    ret
# W17 changes the stack position. It stays in emulation.
observe W18
    mov edi, edi
    xor eax, eax
    cmp edi, 10
    setbe al
    ret
observe X01
    xor eax, eax
    .byte 0x81, 0xff
    .long 11
    setb al
    ret
observe X02
    xor eax, eax
    .byte 0x81, 0xf9
    .long 11
    setb al
    ret
observe X03
    .byte 0x81, 0xff
    .long 11
    sbb eax, eax
    neg eax
    ret
observe X04
    .byte 0x81, 0xf9
    .long 11
    sbb eax, eax
    neg eax
    ret
observe X05
    xor eax, eax
    cmp edi, -128
    setb al
    ret
observe X06
    xor eax, eax
    cmp edi, 128
    setb al
    ret
observe X07
    xor eax, eax
    cmp ecx, -1
    setbe al
    ret
observe X08
    xor ebx, ebx
    xor eax, eax
    cmp ecx, 10
    setbe al
    ret
observe X09
    mov byte ptr [rsp + 8], 0x43
    xor eax, eax
    cmp ecx, 10
    setbe al
    ret
observe X10
    mov byte ptr [rsp + 8], 0x43
    mov byte ptr [rsp + 8], 0xa5
    xor eax, eax
    cmp ecx, 10
    setbe al
    ret
