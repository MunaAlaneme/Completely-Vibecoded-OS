; Goose OS - boot.asm (NASM, i386 Multiboot1)
; nasm -felf32 boot.asm -o boot.o

BITS 32

MB_MAGIC    equ 0x1BADB002
MB_ALIGN    equ 1<<0
MB_MEMINFO  equ 1<<1
MB_VIDMODE  equ 1<<2
MB_FLAGS    equ MB_ALIGN | MB_MEMINFO | MB_VIDMODE
MB_CHECKSUM equ -(MB_MAGIC + MB_FLAGS)

section .multiboot align=4
    dd MB_MAGIC
    dd MB_FLAGS
    dd MB_CHECKSUM
    dd 0, 0, 0, 0, 0
    dd 0      ; linear graphics
    dd 1280
    dd 720
    dd 32

section .bss align=16
stack_bottom: resb 32768
stack_top:

section .text
global _start
extern kernel_main

_start:
    cli
    mov esp, stack_top
    push ebx
    push eax
    call kernel_main
.hang:
    hlt
    jmp .hang

section .note.GNU-stack noalloc noexec nowrite progbits
