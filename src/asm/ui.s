    .intel_syntax noprefix
    .text
    .global asm_fill_rect

# void asm_fill_rect(u32* buf, i32 stride, i32 sw, i32 sh, i32 x, i32 y, i32 w, i32 h, u32 color)
# cdecl
asm_fill_rect:
    push ebp
    mov ebp, esp
    push ebx
    push esi
    push edi
    sub esp, 16

    mov esi, [ebp+16]   # sw
    mov edi, [ebp+20]   # sh

    # x0 = max(x,0)
    mov eax, [ebp+24]
    test eax, eax
    jns 1f
    xor eax, eax
1:  mov [ebp-4], eax

    # y0 = max(y,0)
    mov eax, [ebp+28]
    test eax, eax
    jns 1f
    xor eax, eax
1:  mov [ebp-8], eax

    # x1 = min(x+w, sw)
    mov eax, [ebp+24]
    add eax, [ebp+32]
    cmp eax, esi
    jle 1f
    mov eax, esi
1:  mov [ebp-12], eax

    # y1 = min(y+h, sh)
    mov eax, [ebp+28]
    add eax, [ebp+36]
    cmp eax, edi
    jle 1f
    mov eax, edi
1:  mov [ebp-16], eax

    mov eax, [ebp-12]
    cmp eax, [ebp-4]
    jle .Ldone
    mov eax, [ebp-16]
    cmp eax, [ebp-8]
    jle .Ldone

    mov edx, [ebp-8]    # row = y0
.Lrow:
    cmp edx, [ebp-16]
    jge .Ldone
    mov eax, edx
    imul eax, [ebp+12]  # row*stride
    add eax, [ebp-4]    # +x0
    shl eax, 2
    add eax, [ebp+8]    # buf + offset
    mov ecx, [ebp-12]
    sub ecx, [ebp-4]    # count
    mov ebx, [ebp+40]   # color
.Lcol:
    test ecx, ecx
    jle .Lnext
    mov [eax], ebx
    add eax, 4
    dec ecx
    jmp .Lcol
.Lnext:
    inc edx
    jmp .Lrow

.Ldone:
    add esp, 16
    pop edi
    pop esi
    pop ebx
    pop ebp
    ret

    .att_syntax prefix
