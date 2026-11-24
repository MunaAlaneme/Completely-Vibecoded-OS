#![no_std]
#![no_main]

use core::panic::PanicInfo;

#[inline(never)]
#[panic_handler]
fn panic(_info: &PanicInfo) -> ! {
    loop {
        unsafe { core::arch::asm!("hlt"); }
    }
}

const SCREEN_W: usize = 800;
const SCREEN_H: usize = 600;

#[repr(C)]
pub struct MultibootInfo {
    pub flags: u32,
    pub mem_lower: u32,
    pub mem_upper: u32,
    pub boot_device: u32,
    pub cmdline: u32,
    pub mods_count: u32,
    pub mods_addr: u32,
    pub syms: [u32; 4],
    pub mmap_length: u32,
    pub mmap_addr: u32,
    pub drives_length: u32,
    pub drives_addr: u32,
    pub config_table: u32,
    pub boot_loader_name: u32,
    pub apm_table: u32,
    pub vbe_control_info: u32,
    pub vbe_mode_info: u32,
    pub vbe_mode: u16,
    pub vbe_interface_seg: u16,
    pub vbe_interface_off: u16,
    pub vbe_interface_len: u16,
    pub framebuffer_addr: u64,
    pub framebuffer_pitch: u32,
    pub framebuffer_width: u32,
    pub framebuffer_height: u32,
    pub framebuffer_bpp: u8,
    pub framebuffer_type: u8,
}

pub struct SpringButton {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    pub pos: i32,
    pub vel: i32,
    pub target: i32,
}

impl SpringButton {
    pub fn update(&mut self) {
        let force = (self.target - self.pos) * 180 / 1000;
        self.vel = (self.vel + force) * 720 / 1000;
        self.pos += self.vel;
        if self.pos < 0 { self.pos = 0; self.vel = 0; }
        if self.pos > 1250 { self.pos = 1250; }
    }
}

static mut BACKBUFFER: [u32; SCREEN_W * SCREEN_H] = [0; SCREEN_W * SCREEN_H];

#[inline(always)]
fn alpha_blend(fg: u32, bg: u32, alpha: u8) -> u32 {
    let inv = 255 - alpha as u32;
    let r = (((fg >> 16) & 0xFF) * alpha as u32 + ((bg >> 16) & 0xFF) * inv) >> 8;
    let g = (((fg >> 8)  & 0xFF) * alpha as u32 + ((bg >> 8)  & 0xFF) * inv) >> 8;
    let b = (( fg        & 0xFF) * alpha as u32 + ( bg        & 0xFF) * inv) >> 8;
    (r << 16) | (g << 8) | b
}

fn draw_glass_rect(backbuffer: &mut [u32; SCREEN_W * SCREEN_H], x: i32, y: i32, w: i32, h: i32, alpha: u8, tint: u32) {
    let x0 = if x < 0 { 0 } else { x as usize };
    let y0 = if y < 0 { 0 } else { y as usize };
    let x1 = if x + w > SCREEN_W as i32 { SCREEN_W } else { (x + w) as usize };
    let y1 = if y + h > SCREEN_H as i32 { SCREEN_H } else { (y + h) as usize };

    for row in y0..y1 {
        let row_offset = row * SCREEN_W;
        for col in x0..x1 {
            let idx = row_offset + col;
            backbuffer[idx] = alpha_blend(tint, backbuffer[idx], alpha);
        }
    }
}

#[no_mangle]
pub extern "C" fn kernel_main(_magic: u32, mbi: *const MultibootInfo) -> ! {
    let mut fb_addr: *mut u32 = 0xFD000000 as *mut u32;

    unsafe {
        if !mbi.is_null() && ((*mbi).flags & (1 << 12)) != 0 {
            if (*mbi).framebuffer_addr != 0 {
                fb_addr = (*mbi).framebuffer_addr as *mut u32;
            }
        }
    }

    let mut btn = SpringButton {
        x: 350,
        y: 280,
        w: 140,
        h: 46,
        pos: 0,
        vel: 0,
        target: 1000,
    };

    loop {
        btn.update();

        unsafe {
            for y in 0..SCREEN_H {
                let row_offset = y * SCREEN_W;
                for x in 0..SCREEN_W {
                    let r = 16 + (y * 28) / SCREEN_H + (x * 22) / SCREEN_W;
                    let g = 45 + (y * 72) / SCREEN_H;
                    let b = 110 + (y * 115) / SCREEN_H - (x * 18) / SCREEN_W;
                    BACKBUFFER[row_offset + x] = ((r as u32) << 16) | ((g as u32) << 8) | (b as u32);
                }
            }

            let expand = (btn.pos * 6) / 1000;
            let bx = btn.x - expand / 2;
            let by = btn.y - expand / 2;
            let bw = btn.w + expand;
            let bh = btn.h + expand;

            draw_glass_rect(&mut BACKBUFFER, bx, by, bw, bh, 238, 0x002563EB);

            for i in 0..(SCREEN_W * SCREEN_H) {
                *fb_addr.add(i) = BACKBUFFER[i];
            }
        }

        for _ in 0..150000 {
            core::hint::spin_loop();
        }
    }
}
