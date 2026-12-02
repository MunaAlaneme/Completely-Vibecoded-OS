; =============================================================================
; Custom minimal i386 bootloader for Goose OS (NASM, MBR stage1+2).
;
; Replaces GRUB when desired. Builds a MULTIBOOT1-compatible info block so the
; kernel (kernel.asm) boots unchanged. GRUB remains the default ISO path.
;
; Steps: BIOS -> real mode -> A20 -> load flat kernel.bin to 1MB -> GDT ->
; protected mode -> minimal multiboot info (mem) -> jump to kernel.
;
; Build:
;   nasm -fbin boot/bootloader.asm -o build/boot.bin
;   i686-elf-objcopy -O binary build/kernel-x86.elf build/kernel.bin
;   cat build/boot.bin build/kernel.bin > build/boot.img  (then pad kernel slot)
;   qemu-system-i386 -drive format=raw,file=build/boot.img -m 100M -vga std
;
; NOTE: This custom loader does NOT set a VESA/VBE LFB. Use QEMU `-vga std`
; with the kernel's default framebuffer, or prefer GRUB for 1280x720 graphics.
; =============================================================================

BITS 16
ORG 0x7C00

KERNEL_ADDR     equ 0x100000      ; 1MB
KERNEL_LBA      equ 1             ; kernel.bin starts at sector 1 (LBA1)
KERNEL_SECTORS  equ 512           ; up to 256KB; enough for this kernel slice
KERNEL_LOAD_SEG equ 0x0800        ; stage chunks to 0x8000 then move to extended
KERNEL_CHUNK    equ 32            ; sectors per chunk (16KB)

MB_INFO         equ 0x90000       ; minimal multiboot info
MB_MAGIC        equ 0x2BADB002
FLAG_MEM        equ 0x00000001
MB_MEM_LOWER    equ 640
MB_MEM_UPPER    equ 380*1024
start:
    cli
    xor ax, ax
    mov ds, ax
    mov es, ax
    mov ss, ax
    mov sp, 0x7C00
    sti

    call serial_init

    ; ---- enable A20 ----
    call enable_a20

    ; ---- load kernel in chunks, move each to extended memory (1MB+) ----
    mov dword [kdest], KERNEL_ADDR
    mov dword [klba], KERNEL_LBA
load_loop:
    ; read KERNEL_CHUNK sectors -> 0x8000
    mov word [dap+4], KERNEL_CHUNK
    mov word [dap+8], 0
    mov word [dap+10], KERNEL_LOAD_SEG
    mov eax, [klba]
    mov [dap+12], eax
    mov si, dap
    mov dl, 0x80
    mov ah, 0x42
    int 0x13
    jc disk_err

    ; int15h AH=0x87: copy KERNEL_CHUNK*512 bytes 0x8000 -> kdest
    ; source phys = 0x8000
    mov word [move_gdt + 16 + 0], KERNEL_CHUNK*512 - 1   ; src limit
    mov word [move_gdt + 16 + 2], 0x8000                 ; src base lo
    mov byte  [move_gdt + 16 + 4], 0x00                  ; src base mid
    mov byte  [move_gdt + 16 + 5], 0x93                  ; src access
    mov byte  [move_gdt + 16 + 6], 0x00                  ; src flags
    mov byte  [move_gdt + 16 + 7], 0x00                  ; src base hi
    ; dest
    mov word [move_gdt + 24 + 0], KERNEL_CHUNK*512 - 1
    mov eax, [kdest]
    mov [move_gdt + 24 + 2], ax
    shr eax, 16
    mov [move_gdt + 24 + 4], al
    mov byte  [move_gdt + 24 + 5], 0x93
    mov byte  [move_gdt + 24 + 6], 0x00
    mov byte  [move_gdt + 24 + 7], ah
    mov si, move_gdt
    mov cx, KERNEL_CHUNK*512 / 2
    mov ah, 0x87
    int 0x15

    ; advance
    mov eax, [klba]
    add eax, KERNEL_CHUNK
    mov [klba], eax
    mov eax, [kdest]
    add eax, KERNEL_CHUNK*512
    mov [kdest], eax
    cmp eax, KERNEL_ADDR + KERNEL_MAX
    jae load_done
    jmp load_loop
load_done:

    ; ---- switch to protected mode ----
    cli
    lgdt [gdt_desc]
    mov eax, cr0
    or eax, 1
    mov cr0, eax
    jmp 0x08:pm_entry

disk_err:
    ; print AH status in hex to serial
    push ax
    shr ah, 4
    call print_nibble_serial
    pop ax
    and ah, 0x0F
    call print_nibble_serial
    mov si, msg_crlf
    call print_serial
    mov si, msg_disk
    call print_serial
.h: jmp .h

enable_a20:
    in al, 0x92
    or al, 2
    out 0x92, al
    ret

; minimal COM1 serial init
serial_init:
    mov dx, 0x3FB
    mov al, 0x83
    out dx, al
    mov dx, 0x3F8
    mov al, 1
    out dx, al
    mov dx, 0x3F9
    xor al, al
    out dx, al
    mov dx, 0x3FB
    mov al, 3
    out dx, al
    ret

print_nibble_serial:
    mov dx, 0x3F8+5
.wn:
    in al, dx
    test al, 0x20
    jz .wn
    mov dx, 0x3F8
    mov al, ah
    add al, '0'
    cmp al, '9'
    jle .nok
    add al, 7
.nok:
    out dx, al
    ret
print_serial:
    lodsb
    test al, al
    jz .sd
    mov dx, 0x3F8+5
.wait:
    in al, dx
    test al, 0x20
    jz .wait
    mov dx, 0x3F8
    mov al, [si-1]
    out dx, al
    jmp print_serial
.sd: ret

; ---- 16-bit data ----
msg_disk db 0
msg_crlf db 0
dap db 0x10,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0
klba dd 0
kdest dd 0
; int15 0x87 move-block GDT (6 descriptors = 48 bytes)
move_gdt times 43 db 0
KERNEL_MAX equ KERNEL_ADDR + 1024*1024   ; up to 1MB kernel

; ---- GDT ----
gdt_start:
    dq 0
    dw 0xFFFF, 0x0000, 0x9A00, 0x00CF   ; code 0x08
    dw 0xFFFF, 0x0000, 0x9200, 0x00CF   ; data 0x10
gdt_end:
gdt_desc:
    dw gdt_end - gdt_start - 1
    dd gdt_start

; ============================= 32-bit =======================================
BITS 32
pm_entry:
    mov ax, 0x10
    mov ds, ax
    mov es, ax
    mov ss, ax
    mov fs, ax
    mov gs, ax
    mov esp, 0x90000

    ; ---- build minimal multiboot info at MB_INFO (32-bit addressing) ----
    mov edi, MB_INFO
    xor eax, eax
    mov ecx, 32
    cld
    rep stosd
    mov dword [MB_INFO + 0], FLAG_MEM
    mov dword [MB_INFO + 4], MB_MEM_LOWER
    mov dword [MB_INFO + 8], MB_MEM_UPPER

    ; serial: PM ok
    mov dx, 0x3F8+5
.w: in al, dx
    test al, 0x20
    jz .w
    mov dx, 0x3F8
    mov al, 'P'
    out dx, al

    ; ---- jump to kernel ----
    mov eax, MB_MAGIC
    mov ebx, MB_INFO
    jmp KERNEL_ADDR

; ============================= padding ======================================
times 510-($-$$) db 0
dw 0xAA55
