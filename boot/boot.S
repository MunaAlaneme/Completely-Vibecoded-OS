/* Multiboot 1 Header for i386 Rust Kernel */
.set ALIGN,    1<<0
.set MEMINFO,  1<<1
.set VIDMODE,  1<<2        /* request a framebuffer video mode */
.set FLAGS,    ALIGN | MEMINFO | VIDMODE
.set MAGIC,    0x1BADB002
.set CHECKSUM, -(MAGIC + FLAGS)

.section .multiboot
.align 4
.long MAGIC
.long FLAGS
.long CHECKSUM
/* address fields (only meaningful with flag bit16; present for layout) */
.long 0 /* header_addr   */
.long 0 /* load_addr     */
.long 0 /* load_end_addr */
.long 0 /* bss_end_addr  */
.long 0 /* entry_addr    */
/* video mode request (flag bit2) */
.long 0    /* mode_type: 0 = linear graphics */
.long 1280 /* width  */
.long 720  /* height */
.long 32   /* depth  */

.section .bss
.align 16
stack_bottom:
.skip 32768
stack_top:

.section .text
.global _start_multiboot
.type _start_multiboot, @function
_start_multiboot:
    cli
    mov $stack_top, %esp
    push %ebx
    push %eax
    call kernel_main
1:  hlt
    jmp 1b

.section .note.GNU-stack,"",@progbits
