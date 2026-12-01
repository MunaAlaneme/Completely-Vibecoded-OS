# 32-bit x86 assembly cursor renderer (Goose OS).
#
# ABI (cdecl):
#   void goose_cursor_draw_scaled(uint32_t *bb, int stride, int sw, int sh,
#                                 int x, int y, int dw, int dh, int kind)
#   void goose_cursor_draw(uint32_t *bb, int stride, int sw, int sh,
#                          int x, int y, int pressed, int kind)
#   uint32_t goose_cursor_version(void)
#
# kind: 0=arrow (xdos 11x16), 1=text I-beam, 2=crosshair.
# Hotspot is top-left tip. Transparent pixels are not drawn.
# Clipped to framebuffer bounds. Nearest-neighbor integer scaling.

    .code32
    .intel_syntax noprefix

    .section .rodata
    .align 4
.L_arrow:
    .ascii "X.........."
    .ascii "XX........."
    .ascii "XoX........"
    .ascii "XooX......."
    .ascii "XoooX......"
    .ascii "XooooX....."
    .ascii "XoooooX...."
    .ascii "XooooooX..."
    .ascii "XoooooooX.."
    .ascii "XooooooooX."
    .ascii "XoooooXXXXX"
    .ascii "XooXooX...."
    .ascii "XoX.XooX..."
    .ascii "XX..XooX..."
    .ascii "X....XooX.."
    .ascii ".....XXX..."
    .byte 0

    .section .text
    .p2align 4

# Put one pixel: args on stack: bb,stride,sw,sh,x,y,color (cdecl, caller cleans)
.L_put:
    mov eax, [esp + 20]         # x
    test eax, eax
    js .L_put_ret
    cmp eax, [esp + 12]         # sw
    jge .L_put_ret
    mov edx, [esp + 24]         # y
    test edx, edx
    js .L_put_ret
    cmp edx, [esp + 16]         # sh
    jge .L_put_ret
    imul edx, [esp + 8]         # y * stride
    add edx, eax
    mov eax, [esp + 4]          # bb
    mov ecx, [esp + 28]         # color
    mov [eax + edx*4], ecx
.L_put_ret:
    ret

    .globl goose_cursor_draw_scaled
    .type goose_cursor_draw_scaled, @function
goose_cursor_draw_scaled:
    push ebp
    mov ebp, esp
    push ebx
    push esi
    push edi
    sub esp, 48                 # locals below ebp-12 (saved regs)

    # [ebp-16]=bb [ebp-20]=x [ebp-24]=y [ebp-28]=dw [ebp-32]=dh
    # [ebp-36]=dy [ebp-40]=sy [ebp-44]=row_acc
    # [ebp-48]=dx [ebp-52]=sx [ebp-56]=col_acc [ebp-60]=stride/sw/sh cache not needed

    mov eax, [ebp + 8]
    test eax, eax
    jz .L_done
    cmp dword ptr [ebp + 12], 0
    jle .L_done
    cmp dword ptr [ebp + 16], 0
    jle .L_done
    cmp dword ptr [ebp + 20], 0
    jle .L_done

    mov [ebp - 16], eax
    mov eax, [ebp + 24]
    mov [ebp - 20], eax
    mov eax, [ebp + 28]
    mov [ebp - 24], eax
    mov eax, [ebp + 32]
    cmp eax, 1
    jge 1f
    mov eax, 1
1:  mov [ebp - 28], eax
    mov eax, [ebp + 36]
    cmp eax, 1
    jge 1f
    mov eax, 1
1:  mov [ebp - 32], eax

    mov eax, [ebp + 40]
    cmp eax, 1
    je .L_text
    cmp eax, 2
    je .L_cross

    # ---- Arrow: nearest-neighbor scale of 11x16 bitmap --------------------
    mov dword ptr [ebp - 36], 0     # dy
    mov dword ptr [ebp - 40], 0     # sy
    mov dword ptr [ebp - 44], 0     # row_acc
.L_row:
    mov eax, [ebp - 36]
    cmp eax, [ebp - 32]
    jge .L_done

    mov dword ptr [ebp - 48], 0     # dx
    mov dword ptr [ebp - 52], 0     # sx
    mov dword ptr [ebp - 56], 0     # col_acc
.L_col:
    mov eax, [ebp - 48]
    cmp eax, [ebp - 28]
    jge .L_next_row

    # ch = arrow[sy*11 + sx]
    mov ecx, [ebp - 40]
    imul ecx, ecx, 11
    add ecx, [ebp - 52]
    lea edx, [ .L_arrow ]
    movzx edx, byte ptr [edx + ecx]
    cmp dl, '.'
    je .L_next_col

    xor eax, eax                    # 'o' -> black
    cmp dl, 'X'
    jne .L_color_ok
    mov eax, 0x00FFFFFF
.L_color_ok:
    # px = x + dx, py = y + dy
    mov ecx, [ebp - 20]
    add ecx, [ebp - 48]             # px
    js .L_next_col
    cmp ecx, [ebp + 16]             # sw
    jge .L_next_col
    mov ebx, [ebp - 24]
    add ebx, [ebp - 36]             # py
    js .L_next_col
    cmp ebx, [ebp + 20]             # sh
    jge .L_next_col
    imul ebx, [ebp + 12]            # py * stride
    add ebx, ecx
    mov edi, [ebp - 16]             # bb
    mov [edi + ebx*4], eax

.L_next_col:
    # sx accumulator: col_acc += 11; while col_acc >= dw { col_acc-=dw; sx++ }
    mov eax, [ebp - 56]
    add eax, 11
    mov [ebp - 56], eax
.L_col_acc:
    mov eax, [ebp - 56]
    cmp eax, [ebp - 28]
    jl .L_col_acc_done
    sub eax, [ebp - 28]
    mov [ebp - 56], eax
    inc dword ptr [ebp - 52]
    jmp .L_col_acc
.L_col_acc_done:
    inc dword ptr [ebp - 48]
    jmp .L_col

.L_next_row:
    mov eax, [ebp - 44]
    add eax, 16
    mov [ebp - 44], eax
.L_row_acc:
    mov eax, [ebp - 44]
    cmp eax, [ebp - 32]
    jl .L_row_acc_done
    sub eax, [ebp - 32]
    mov [ebp - 44], eax
    inc dword ptr [ebp - 40]
    jmp .L_row_acc
.L_row_acc_done:
    inc dword ptr [ebp - 36]
    jmp .L_row

.L_text:
    xor ebx, ebx
.L_t_v:
    cmp ebx, 17
    jge .L_t_h
    mov eax, [ebp + 28]
    add eax, ebx
    push 0x00000000
    push eax
    push dword ptr [ebp + 24]
    push dword ptr [ebp + 20]
    push dword ptr [ebp + 16]
    push dword ptr [ebp + 12]
    push dword ptr [ebp + 8]
    call .L_put
    add esp, 28
    inc ebx
    jmp .L_t_v
.L_t_h:
    mov ebx, -3
.L_t_hl:
    cmp ebx, 4
    jge .L_done
    mov eax, [ebp + 24]
    add eax, ebx
    push 0x00000000
    push dword ptr [ebp + 28]
    push eax
    push dword ptr [ebp + 20]
    push dword ptr [ebp + 16]
    push dword ptr [ebp + 12]
    push dword ptr [ebp + 8]
    call .L_put
    add esp, 28
    mov eax, [ebp + 24]
    add eax, ebx
    mov edx, [ebp + 28]
    add edx, 16
    push 0x00000000
    push edx
    push eax
    push dword ptr [ebp + 20]
    push dword ptr [ebp + 16]
    push dword ptr [ebp + 12]
    push dword ptr [ebp + 8]
    call .L_put
    add esp, 28
    inc ebx
    jmp .L_t_hl

.L_cross:
    mov ebx, -3
.L_c_l:
    cmp ebx, 4
    jge .L_done
    mov eax, [ebp + 24]
    add eax, ebx
    push 0x00FFFFFF
    push dword ptr [ebp + 28]
    push eax
    push dword ptr [ebp + 20]
    push dword ptr [ebp + 16]
    push dword ptr [ebp + 12]
    push dword ptr [ebp + 8]
    call .L_put
    add esp, 28
    mov eax, [ebp + 28]
    add eax, ebx
    push 0x00FFFFFF
    push eax
    push dword ptr [ebp + 24]
    push dword ptr [ebp + 20]
    push dword ptr [ebp + 16]
    push dword ptr [ebp + 12]
    push dword ptr [ebp + 8]
    call .L_put
    add esp, 28
    inc ebx
    jmp .L_c_l

.L_done:
    add esp, 48
    pop edi
    pop esi
    pop ebx
    pop ebp
    ret
    .size goose_cursor_draw_scaled, . - goose_cursor_draw_scaled

    .globl goose_cursor_draw
    .type goose_cursor_draw, @function
goose_cursor_draw:
    push ebp
    mov ebp, esp
    push dword ptr [ebp + 36]   # kind
    push 16                     # dh
    push 11                     # dw
    push dword ptr [ebp + 28]   # y
    push dword ptr [ebp + 24]   # x
    push dword ptr [ebp + 20]   # sh
    push dword ptr [ebp + 16]   # sw
    push dword ptr [ebp + 12]   # stride
    push dword ptr [ebp + 8]    # bb
    call goose_cursor_draw_scaled
    add esp, 36
    pop ebp
    ret
    .size goose_cursor_draw, . - goose_cursor_draw

    .globl goose_cursor_version
    .type goose_cursor_version, @function
goose_cursor_version:
    mov eax, 5
    ret
    .size goose_cursor_version, . - goose_cursor_version

    .section .note.GNU-stack,"",@progbits
