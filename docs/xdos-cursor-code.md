# Cursor / mouse code from `xdos-main`

> **Port status:** the exact `arrow:` bitmap and `cursor:` renderer are now live
> in this OS at `src/asm/cursor.s` (32-bit x86 assembly), wrapped by
> `src/goose/cursor.rs`.
> `CURSOR_H` is 16; `X`=white, `o`=black, `.`=transparent.
>
> **Lag fix:** the arrow is no longer inside the cached scene. `ui::render_scene`
> draws the desktop without it; `goose::cursor::draw_cursor_live` restores the
> previous arrow area from the scene backbuffer and draws the xdos arrow
> **directly into the hardware framebuffer** (nearest-neighbour scaled for
> DPI/resize). A mouse move is ~176 pixel writes, not a 1280×720 redraw.
> Host QEMU cursor stays hidden with `show-cursor=off`.

Source: `xdos-main/kernel/kernel.asm` (workspace copy:
`/Users/mac/Downloads/CompletelyVibecodedOS/xdos-main`). The older sibling
`/Users/mac/Downloads/xdos-main` has the same `cursor:` routine but lacks the
wheel-aware `mouse_init` shown here.

This is the complete **cursor drawing + PS/2 mouse input** path. All code is
NASM, 32-bit, and draws into the software back buffer `BACK` before `blit`.

---

## 1. Geometry / framebuffer constants

From `xdos-main/include/defs.inc`:

```asm
WIDTH   equ 1024
HEIGHT  equ 768
BACK    equ 0x1000000   ; back buffer

lfb     equ 0x5000      ; filled by VBE
pitch   equ 0x5004
```

---

## 2. i8042 / PS/2 mouse low-level helpers + init

`kernel.asm` lines 171–240:

```asm
kwait:
    in al, 0x64
    test al, 2
    jnz kwait
    ret

kread:
    in al, 0x64
    test al, 1
    jz kread
    in al, 0x60
    ret

kcmd:
    push eax
    call kwait
    pop eax
    out 0x64, al
    ret

kdata:
    push eax
    call kwait
    pop eax
    out 0x60, al
    ret

mwrite:                 ; send byte to mouse (0xD4 + data + ack)
    push eax
    mov al, 0xD4
    call kcmd
    pop eax
    call kdata
    call kread
    ret

mouse_init:
    mov al, 0xA8
    call kcmd
    mov al, 0x20
    call kcmd
    call kread
    and al, 0xDC        ; no irqs, mouse clock on
    push eax
    mov al, 0x60
    call kcmd
    pop eax
    call kdata
    mov al, 0xF6
    call mwrite
    ; 200,100,80 = wheel on
    mov esi, imps
.r:
    lodsb
    test al, al
    jz .id
    call mwrite
    jmp .r
.id:
    ; id 3 = wheel, 4-byte packets
    mov al, 0xF2
    call mwrite
    call kread
    cmp al, 3
    jne .e
    mov byte [mpsz], 4
.e:
    mov al, 0xF4        ; enable reporting
    call mwrite
    ret
```

---

## 3. Polled input + packet decode

`kernel.asm` lines 242–336. Called once per main-loop iteration via `call poll`.

```asm
poll:
    in al, 0x64
    test al, 1
    jz .out
    mov ah, al
    in al, 0x60
    test ah, 0x20       ; mouse?
    jnz .mouse
    call key
    jmp poll
.mouse:
    call mbyte
    jmp poll
.out:
    ret

; bit 3 always set in byte 0; resync on it
mbyte:
    mov ebx, [midx]
    test ebx, ebx
    jnz .store
    test al, 8
    jz .done
.store:
    mov [mpkt+ebx], al
    inc ebx
    mov [midx], ebx
    cmp ebx, [mpsz]
    jb .done
    and dword [midx], 0

    ; wheel -> browser scroll
    movsx eax, byte [mpkt+3]
    test eax, eax
    jz .nz
    movzx ebx, byte [zord+NWIN-1]
    cmp ebx, A_BROWSE
    jne .nz
    imul eax, eax, 66
    call scroll
.nz:
    movzx eax, byte [mpkt+1]
    test byte [mpkt], 0x10
    jz .xp
    or eax, 0xFFFFFF00
.xp:
    add [mx], eax
    movzx eax, byte [mpkt+2]
    test byte [mpkt], 0x20
    jz .yp
    or eax, 0xFFFFFF00
.yp:
    sub [my], eax       ; y is flipped
    cmp dword [mx], 0
    jge .a
    and dword [mx], 0
.a:
    cmp dword [mx], WIDTH-1
    jle .b
    mov dword [mx], WIDTH-1
.b:
    cmp dword [my], 0
    jge .c
    and dword [my], 0
.c:
    cmp dword [my], HEIGHT-1
    jle .d
    mov dword [my], HEIGHT-1
.d:
    mov dword [dirty], 1
    movzx eax, byte [mpkt]
    and eax, 3
    mov ebx, [btn]
    mov [btn], eax
    xor ebx, eax
    test bl, 1
    jz .right
    test al, 1
    jz .up
    xor ebp, ebp
    call press
    jmp .held
.up:
    or dword [drag], -1
    jmp .held
.right:
    test bl, al
    jz .held
    mov ebp, 1
    call press
.held:
    test byte [btn], 1
    je .done
    call dragging
.done:
    ret
```

### Drag handling (called while left button held)

`kernel.asm` lines 338–355:

```asm
dragging:
    mov eax, [drag]
    cmp eax, 0
    jl paint_stroke
    imul eax, WSIZE
    lea esi, [wins+eax]
    mov eax, [mx]
    sub eax, [dragx]
    mov [esi+WX], eax
    mov eax, [my]
    sub eax, [dragy]
    cmp eax, 0
    jge .ok
    xor eax, eax
.ok:
    mov [esi+WY], eax
.out:
    ret
```

> Click routing (`press`, lines 357–528) is UI hit-testing (menus, windows,
> icons, context menus), not cursor rendering, so it is not duplicated here.
> It is invoked from `mbyte` above.

---

## 4. The cursor renderer

`kernel.asm` lines 1586–1619:

```asm
cursor:
    mov esi, arrow
    xor ebp, ebp            ; row
.r:
    xor ecx, ecx            ; column
.c:
    mov al, [esi]
    inc esi
    cmp al, '.'             ; transparent
    je .n
    mov edx, 0x000000       ; 'o' -> black
    cmp al, 'X'
    je .p
    mov edx, 0xFFFFFF       ; 'X' -> white
.p:
    mov eax, [mx]
    add eax, ecx
    cmp eax, WIDTH
    jae .n
    mov ebx, [my]
    add ebx, ebp
    cmp ebx, HEIGHT
    jae .n
    imul ebx, WIDTH
    add ebx, eax
    mov [BACK+ebx*4], edx   ; 32-bit ARGB back buffer
.n:
    inc ecx
    cmp ecx, 11             ; arrow is 11 px wide
    jb .c
    inc ebp
    cmp ebp, 16             ; 16 px tall
    jb .r
    ret
```

### Arrow bitmap

`kernel.asm` lines 1776–1792 — **11 × 16**, `X` = white, `o` = black,
`.` = transparent:

```asm
arrow:
    db 'X..........'
    db 'XX.........'
    db 'XoX........'
    db 'XooX.......'
    db 'XoooX......'
    db 'XooooX.....'
    db 'XoooooX....'
    db 'XooooooX...'
    db 'XoooooooX..'
    db 'XooooooooX.'
    db 'XoooooXXXXX'
    db 'XooXooX....'
    db 'XoX.XooX...'
    db 'XX..XooX...'
    db 'X....XooX..'
    db '.....XXX...'
```

---

## 5. Where it is called

`kernel.asm` lines 1621–1642 (`scene`) — cursor is drawn **last**, after wallpaper,
icons, windows, taskbar and start menu, then the whole back buffer is blitted:

```asm
scene:
    mov esi, WALL
    mov edi, BACK
    mov ecx, WIDTH*HEIGHT
    rep movsd
    call icons
    xor ecx, ecx
.w:
    movzx eax, byte [zord+ecx]
    call window
    inc ecx
    cmp ecx, NWIN
    jb .w
    call taskbar
    call startmenu
    call draw_ctx
    call cursor            ; <- cursor on top
    xor eax, eax
    xor ebx, ebx
    mov ecx, WIDTH
    mov edx, HEIGHT
    jmp blit
```

It is also redrawn in the game fast path (`fastframe`, line 96), and `mouse_init`
is called once at boot (line 13). The main loop calls `poll` at line 22.

---

## 6. State variables

`kernel.asm` lines 1652–1661 and 1676–1677:

```asm
mx      dd 512
my      dd 384
btn     dd 0
midx    dd 0               ; packet byte index
mpsz    dd 3               ; 3 = plain, 4 = wheel mouse
imps    db 0xF3, 200, 0xF3, 100, 0xF3, 80, 0   ; wheel knock
mpkt    db 0, 0, 0, 0
drag    dd -1
dragx   dd 0
dragy   dd 0

dirty   dd 0               ; set by mbyte -> full redraw next frame
```

---

## Behavioural summary

- **Relative PS/2 mouse**, polled (not IRQ-driven); status bit `0x20` distinguishes
  mouse bytes from keyboard bytes on port `0x60`.
- Packet is 3 bytes, or 4 bytes when wheel mode (ID 3) is detected.
- X is added, **Y is subtracted** (PS/2 Y is up-positive).
- Coordinates are clamped to `0..WIDTH-1` / `0..HEIGHT-1`.
- Any mouse activity sets `dirty`, so the full `scene` (including `cursor`) is
  redrawn; there is no per-frame cursor save/restore.
- Buttons come from `mpkt[0] & 3`; left press/release, right press and drag are
  handled in `mbyte`; wheel is routed to the browser scroll.
- Cursor is an opaque 11×16 colour-mapped bitmap composited directly into the
  32-bit back buffer with bounds checks.
