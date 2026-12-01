//! Physical memory manager for **any RAM size** (up to `MAX_PHYS_MEM`) + heap.
//!
//! 100 MB is only the *minimum design target*. We read the Multiboot memory
//! map, size a bitmap frame allocator from actual usable memory, reserve the
//! kernel + static heap, then reserve an **additional dynamic heap region** in
//! the largest usable RAM range. More RAM => more heap => bigger render caches
//! => fewer full-frame redraws (see `goose::render::set_cache_policy`).

#![allow(dead_code)]

use crate::multiboot::{self, MultibootInfo, MMAP_AVAILABLE};

pub const PAGE_SIZE: usize = 4096;
pub const FRAME_SIZE: usize = PAGE_SIZE;

/// Physical addresses below this are reserved (BIOS, IVT, kernel loaded @1MB).
pub const RESERVED_LOW: usize = 0x100000; // 1 MiB

/// Minimum design target: 100 MiB RAM. The kernel runs with more or less.
pub const TARGET_RAM_BYTES: usize = 100 * 1024 * 1024;

/// Cap for the extra dynamic heap (identity paging maps at most 4 GiB).
/// The framebuffer/PCI MMIO hole starts much higher; we stop below it.
pub const MAX_DYN_HEAP_BYTES: usize = 2 * 1024 * 1024 * 1024;
pub const DYN_HEAP_LIMIT_ADDR: usize = 0xF000_0000;

/// Maximum physical memory we track in the frame bitmap (4 GiB).
pub const MAX_PHYS_MEM: u64 = 4 * 1024 * 1024 * 1024;
pub const MAX_FRAMES: usize = (MAX_PHYS_MEM / FRAME_SIZE as u64) as usize; // 1,048,576
pub const BITMAP_BYTES: usize = MAX_FRAMES / 8; // 131,072

/// Small static .bss heap (boots even with tiny RAM). The rest comes from the
/// dynamic heap reserved out of detected RAM in `init()`.
pub const HEAP_SIZE: usize = 2 * 1024 * 1024;

static mut FRAME_BITMAP: [u8; BITMAP_BYTES] = [0; BITMAP_BYTES];
static mut TOTAL_USABLE: usize = 0;
static mut TOTAL_FRAMES: usize = 0;
static mut USED_FRAMES: usize = 0;
static mut MEM_TOP: usize = 0;
/// Extra bump-heap carved from detected RAM (identity-mapped, no page alloc).
static mut DYN_HEAP_BASE: usize = 0;
static mut DYN_HEAP_LEN: usize = 0;

// Kernel heap region.
#[repr(align(16))]
struct HeapRegion([u8; HEAP_SIZE]);
static mut KERNEL_HEAP: HeapRegion = HeapRegion([0; HEAP_SIZE]);

extern "C" {
    static __kernel_end: u8; // provided by linker.ld
}

fn kernel_end() -> usize {
    core::ptr::addr_of!(__kernel_end) as usize
}

fn heap_start() -> usize {
    core::ptr::addr_of!(KERNEL_HEAP) as usize
}

// ---- frame bitmap ops -----------------------------------------------------

#[inline]
fn frame_index(addr: usize) -> usize { addr / FRAME_SIZE }

#[inline]
fn align_up(v: usize, align: usize) -> usize { (v + align - 1) & !(align - 1) }

fn bitmap_set(frame: usize) {
    if frame >= MAX_FRAMES { return; }
    unsafe { FRAME_BITMAP[frame / 8] |= 1 << (frame % 8); }
}
fn bitmap_clear(frame: usize) {
    if frame >= MAX_FRAMES { return; }
    unsafe { FRAME_BITMAP[frame / 8] &= !(1 << (frame % 8)); }
}
fn bitmap_test(frame: usize) -> bool {
    if frame >= MAX_FRAMES { return true; }
    unsafe { (FRAME_BITMAP[frame / 8] & (1 << (frame % 8))) != 0 }
}

/// Mark every frame used, then free available regions from the memory map,
/// then re-reserve low memory + kernel + heap.
pub unsafe fn init(mbi: *const MultibootInfo) {
    // Start with everything reserved.
    let bm = core::ptr::addr_of_mut!(FRAME_BITMAP);
    for i in 0..BITMAP_BYTES { (*bm)[i] = 0xFF; }

    TOTAL_USABLE = multiboot::total_usable_bytes(mbi) as usize;
    MEM_TOP = TOTAL_USABLE;

    // Free available regions.
    let total_frames = core::cmp::min(MAX_FRAMES, (MEM_TOP + FRAME_SIZE - 1) / FRAME_SIZE);
    TOTAL_FRAMES = total_frames;

    let free = |base: usize, len: usize| {
        if len == 0 { return; }
        let start = (base + FRAME_SIZE - 1) / FRAME_SIZE;
        let end = (base + len) / FRAME_SIZE;
        let mut f = start;
        while f < end && f < MAX_FRAMES { bitmap_clear(f); f += 1; }
    };

    // Pick the largest available physical range above the kernel for the
    // dynamic heap. More RAM here means larger render caches / fewer redraws.
    let reserved_end = kernel_end().max(heap_start() + HEAP_SIZE);
    let dyn_start_min = align_up(reserved_end, FRAME_SIZE).max(RESERVED_LOW);
    let mut dyn_best_base = 0usize;
    let mut dyn_best_len = 0usize;
    let mut consider = |base: usize, len: usize| {
        if len == 0 { return; }
        let raw_end = base.saturating_add(len).min(DYN_HEAP_LIMIT_ADDR);
        let b = base.max(dyn_start_min);
        if raw_end <= b { return; }
        let run = ((raw_end - b) / FRAME_SIZE) * FRAME_SIZE;
        if run > dyn_best_len { dyn_best_base = b; dyn_best_len = run; }
    };

    if !mbi.is_null() && ((*mbi).flags & multiboot::FLAG_MMAP) != 0 {
        multiboot::for_each_region(mbi, |r| {
            if r.kind == MMAP_AVAILABLE {
                let base = r.base as usize;
                let len = r.length as usize;
                free(base, len);
                consider(base, len);
            }
        });
    } else if !mbi.is_null() && ((*mbi).flags & multiboot::FLAG_MEM) != 0 {
        // Fallback: assume usable RAM is [1MB .. 1MB + mem_upper*1KB].
        let upper = (*mbi).mem_upper as usize * 1024;
        free(RESERVED_LOW, upper);
        consider(RESERVED_LOW, upper);
    } else {
        // Last resort: assume TARGET_RAM_BYTES usable above 1MB.
        let len = TARGET_RAM_BYTES.saturating_sub(RESERVED_LOW);
        free(RESERVED_LOW, len);
        consider(RESERVED_LOW, len);
    }

    // Re-reserve low 1 MiB.
    let low_frames = RESERVED_LOW / FRAME_SIZE;
    for f in 0..low_frames { bitmap_set(f); }

    // Re-reserve kernel image + static heap.
    let reserved_frames = (reserved_end + FRAME_SIZE - 1) / FRAME_SIZE;
    for f in 0..reserved_frames { bitmap_set(f); }

    // Reserve the dynamic heap region (page-aligned, frame-backed, identity
    // mapped). It is available to `alloc` only after this point.
    if dyn_best_len >= FRAME_SIZE {
        let len = dyn_best_len.min(MAX_DYN_HEAP_BYTES) / FRAME_SIZE * FRAME_SIZE;
        let base = align_up(dyn_best_base, FRAME_SIZE);
        let start_f = frame_index(base);
        let end_f = start_f + len / FRAME_SIZE;
        if end_f <= MAX_FRAMES {
            for f in start_f..end_f { bitmap_set(f); }
            DYN_HEAP_BASE = base;
            DYN_HEAP_LEN = len;
        }
    }

    // Count used.
    let mut used = 0usize;
    for i in 0..total_frames { if bitmap_test(i) { used += 1; } }
    USED_FRAMES = used;
}

pub fn total_usable_bytes() -> usize { unsafe { TOTAL_USABLE } }
pub fn mem_top() -> usize { unsafe { MEM_TOP } }
pub fn total_frames() -> usize { unsafe { TOTAL_FRAMES } }
pub fn used_frames() -> usize { unsafe { USED_FRAMES } }
pub fn free_frames() -> usize { total_frames().saturating_sub(unsafe { USED_FRAMES }) }
pub fn kernel_end_addr() -> usize { kernel_end() }
pub fn heap_region() -> (usize, usize) { (heap_start(), HEAP_SIZE) }
pub fn dynamic_heap_region() -> (usize, usize) { unsafe { (DYN_HEAP_BASE, DYN_HEAP_LEN) } }
pub fn heap_capacity() -> usize { HEAP_SIZE + unsafe { DYN_HEAP_LEN } }

/// Allocate a single physical 4 KiB frame. Returns physical address.
pub fn alloc_frame() -> Option<usize> {
    unsafe {
        let total = TOTAL_FRAMES;
        for f in 0..total {
            if !bitmap_test(f) {
                bitmap_set(f);
                USED_FRAMES += 1;
                return Some(f * FRAME_SIZE);
            }
        }
        None
    }
}

/// Free a previously allocated physical frame.
pub fn free_frame(addr: usize) {
    let f = frame_index(addr);
    unsafe {
        if bitmap_test(f) {
            bitmap_clear(f);
            USED_FRAMES = USED_FRAMES.saturating_sub(1);
        }
    }
}

/// Allocate `n` contiguous physical frames. Returns base physical address.
pub fn alloc_contiguous_frames(n: usize) -> Option<usize> {
    if n == 0 { return Some(0); }
    unsafe {
        let total = TOTAL_FRAMES;
        let mut run = 0usize;
        let mut start = 0usize;
        for f in 0..total {
            if !bitmap_test(f) {
                if run == 0 { start = f; }
                run += 1;
                if run == n {
                    for i in start..start + n { bitmap_set(i); }
                    USED_FRAMES += n;
                    return Some(start * FRAME_SIZE);
                }
            } else {
                run = 0;
            }
        }
        None
    }
}

// ---- kernel heap (bump allocator) ----------------------------------------

use core::alloc::{GlobalAlloc, Layout};
use core::sync::atomic::{AtomicUsize, Ordering};

pub struct KernelAllocator {
    offset: AtomicUsize,       // static .bss heap
    dyn_offset: AtomicUsize,   // extra RAM region
}

impl KernelAllocator {
    pub const fn new() -> Self { KernelAllocator { offset: AtomicUsize::new(0), dyn_offset: AtomicUsize::new(0) } }
    pub fn used(&self) -> usize { self.offset.load(Ordering::Relaxed) + self.dyn_offset.load(Ordering::Relaxed) }
}

unsafe impl GlobalAlloc for KernelAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let align = layout.align().max(1);
        let size = layout.size();

        // 1) static .bss heap (available immediately)
        let base = heap_start();
        loop {
            let cur = self.offset.load(Ordering::Relaxed);
            let start = (cur + align - 1) & !(align - 1);
            let end = match start.checked_add(size) { Some(e) => e, None => return core::ptr::null_mut() };
            if end <= HEAP_SIZE {
                if self.offset.compare_exchange(cur, end, Ordering::SeqCst, Ordering::Relaxed).is_ok() {
                    return (base + start) as *mut u8;
                }
                continue;
            }
            break;
        }

        // 2) extra heap carved from detected RAM (set up in memory::init)
        let (dyn_base, dyn_len) = (DYN_HEAP_BASE, DYN_HEAP_LEN);
        if dyn_len == 0 { return core::ptr::null_mut(); }
        loop {
            let cur = self.dyn_offset.load(Ordering::Relaxed);
            let start = (cur + align - 1) & !(align - 1);
            let end = match start.checked_add(size) { Some(e) => e, None => return core::ptr::null_mut() };
            if end > dyn_len { return core::ptr::null_mut(); }
            if self.dyn_offset.compare_exchange(cur, end, Ordering::SeqCst, Ordering::Relaxed).is_ok() {
                return (dyn_base + start) as *mut u8;
            }
        }
    }

    unsafe fn dealloc(&self, _ptr: *mut u8, _layout: Layout) {
        // Bump allocator: dealloc is a no-op (kernel-lifetime allocations).
    }
}

#[global_allocator]
pub static ALLOCATOR: KernelAllocator = KernelAllocator::new();

pub fn heap_used() -> usize { ALLOCATOR.used() }
