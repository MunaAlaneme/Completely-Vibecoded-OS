; Goose OS - kernel.asm (NASM, i386)
; Real Multiboot1 entry. Assembled with: nasm -felf32 kernel.asm -o kernel_asm.o
; Linked via build.rs (replaces boot/boot.S). Cursor (src/asm/cursor.s) stays linked.

BITS 32

%define ALIGN    (1 << 0)
%define MEMINFO  (1 << 1)
%define VIDMODE  (1 << 2)
%define FLAGS    (ALIGN | MEMINFO | VIDMODE)
%define MAGIC    0x1BADB002
%define CHECKSUM -(MAGIC + FLAGS)

section .multiboot align=4
    dd MAGIC
    dd FLAGS
    dd CHECKSUM
    dd 0            ; header_addr
    dd 0            ; load_addr
    dd 0            ; load_end_addr
    dd 0            ; bss_end_addr
    dd 0            ; entry_addr
    dd 0            ; mode_type: linear graphics
    dd 1280         ; width
    dd 720          ; height
    dd 32           ; depth

section .bss align=16
global stack_bottom
global stack_top
stack_bottom:
    resb 32768
stack_top:

section .text
global _start_multiboot
extern kernel_main

_start_multiboot:
    cli
    mov esp, stack_top
    xor ebp, ebp

    ; Multiboot: EAX = magic, EBX = info pointer
    push ebx
    push eax
    call kernel_main

.hang:
    hlt
    jmp .hang

section .note.GNU-stack noalloc noexec nowrite progbits
