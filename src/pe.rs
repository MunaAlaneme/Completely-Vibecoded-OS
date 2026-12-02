//! **`.exe` support: PE32 loader** (Portable Executable, COFF/i386).
//!
//! Rewritten loader for Goose OS:
//! - Parses MZ/PE32 headers and section table
//! - Loads sections into contiguous image memory
//! - Applies base relocations (HIGHLOW)
//! - Resolves import directory entries to a minimal Win32/kernel shim
//! - Calls the PE entry point as a native Goose app ABI (`i32 fn()`)
//!
//! This is a kernel-space loader for educational/native PE32 apps, not a full
//! Windows userspace. Unsupported cases fail with explicit `PeError`s.

#![allow(dead_code)]

pub const MZ_MAGIC: u16 = 0x5A4D;          // 'MZ'
pub const PE_MAGIC: u32 = 0x00004550;      // 'PE\0\0'
pub const PE32_MAGIC: u16 = 0x10B;
pub const PE32PLUS_MAGIC: u16 = 0x20B;
pub const MACHINE_I386: u16 = 0x14C;

pub const IMAGE_DIRECTORY_ENTRY_EXPORT: usize = 0;
pub const IMAGE_DIRECTORY_ENTRY_IMPORT: usize = 1;
pub const IMAGE_DIRECTORY_ENTRY_BASERELOC: usize = 5;

pub const IMAGE_REL_BASED_ABSOLUTE: u16 = 0;
pub const IMAGE_REL_BASED_HIGHLOW: u16 = 3;

pub const IMAGE_SCN_CNT_CODE: u32 = 0x20;
pub const IMAGE_SCN_MEM_EXECUTE: u32 = 0x2000_0000;
pub const IMAGE_SCN_MEM_READ: u32 = 0x4000_0000;
pub const IMAGE_SCN_MEM_WRITE: u32 = 0x8000_0000;

#[derive(Clone, Copy, Default)]
pub struct Section {
    pub name: [u8; 8],
    pub virtual_size: u32,
    pub virtual_address: u32,
    pub size_of_raw_data: u32,
    pub pointer_to_raw_data: u32,
    pub characteristics: u32,
}

#[derive(Default)]
pub struct PeImage {
    pub machine: u16,
    pub num_sections: u16,
    pub image_base: u32,
    pub entry_rva: u32,
    pub section_alignment: u32,
    pub file_alignment: u32,
    pub size_of_image: u32,
    pub size_of_headers: u32,
    pub subsystem: u16,
    pub is_pe32_plus: bool,
    pub data_directory: [(u32, u32); 16], // (rva, size)
    pub sections: alloc::vec::Vec<Section>,
}

extern crate alloc;

pub const MAX_LOAD_SIZE: usize = 16 * 1024 * 1024;

fn r16(b: &[u8], off: usize) -> u16 { u16::from_le_bytes([b[off], b[off+1]]) }
fn r32(b: &[u8], off: usize) -> u32 { u32::from_le_bytes([b[off], b[off+1], b[off+2], b[off+3]]) }

#[derive(Clone, Copy, PartialEq, Debug)] pub enum PeError { BadMagic, NotI386, Truncated, Unsupported, TooLarge }

/// Parse a PE32 `.exe`.
pub fn parse(image: &[u8]) -> Result<PeImage, PeError> {
    if image.len() < 0x40 { return Err(PeError::Truncated); }
    if r16(image, 0) != MZ_MAGIC { return Err(PeError::BadMagic); }
    let pe_off = r32(image, 0x3C) as usize;
    if pe_off + 24 > image.len() { return Err(PeError::Truncated); }
    if r32(image, pe_off) != PE_MAGIC { return Err(PeError::BadMagic); }

    let coff = pe_off + 4;
    let machine = r16(image, coff);
    if machine != MACHINE_I386 { return Err(PeError::NotI386); }
    let num_sections = r16(image, coff + 2);
    let size_optional = r16(image, coff + 16) as usize;
    let opt = coff + 20;
    if opt + size_optional > image.len() { return Err(PeError::Truncated); }

    let magic = r16(image, opt);
    let is_pe32_plus = magic == PE32PLUS_MAGIC;
    if magic != PE32_MAGIC && !is_pe32_plus { return Err(PeError::Unsupported); }

    let entry_rva = r32(image, opt + 16);
    let image_base = if is_pe32_plus { r32(image, opt + 24) } else { r32(image, opt + 28) }; // low32
    let section_alignment = r32(image, opt + 32);
    let file_alignment = r32(image, opt + 36);
    let size_of_image = r32(image, opt + 56);
    let size_of_headers = r32(image, opt + 60);
    let subsystem = r16(image, opt + 68);
    let num_dirs_off = if is_pe32_plus { opt + 108 } else { opt + 92 };
    let dirs_off = num_dirs_off + 4;
    let mut data_directory = [(0u32, 0u32); 16];
    let num_rva = if num_dirs_off + 4 <= image.len() { r32(image, num_dirs_off).min(16) } else { 16 };
    for i in 0..num_rva as usize {
        let o = dirs_off + i * 8;
        if o + 8 <= image.len() { data_directory[i] = (r32(image, o), r32(image, o + 4)); }
    }

    // sections
    let sec_off = opt + size_optional;
    let mut sections = alloc::vec::Vec::new();
    for i in 0..num_sections as usize {
        let s = sec_off + i * 40;
        if s + 40 > image.len() { return Err(PeError::Truncated); }
        let mut name = [0u8; 8]; name.copy_from_slice(&image[s..s+8]);
        sections.push(Section {
            name,
            virtual_size: r32(image, s + 8),
            virtual_address: r32(image, s + 12),
            size_of_raw_data: r32(image, s + 16),
            pointer_to_raw_data: r32(image, s + 20),
            characteristics: r32(image, s + 36),
        });
    }

    if size_of_image as usize > MAX_LOAD_SIZE { return Err(PeError::TooLarge); }

    Ok(PeImage { machine, num_sections, image_base, entry_rva, section_alignment, file_alignment, size_of_image, size_of_headers, subsystem, is_pe32_plus, data_directory, sections })
}

/// RVA -> offset in a loaded image buffer (RVA layout).
pub fn rva_to_off(img: &PeImage, rva: u32) -> Option<usize> {
    for s in &img.sections {
        let start = s.virtual_address;
        let end = start + s.virtual_size.max(s.size_of_raw_data);
        if rva >= start && rva < end { return Some(rva as usize); }
    }
    if rva < img.size_of_headers { Some(rva as usize) } else { None }
}

/// Load sections into a contiguous buffer at `base`. Returns (image_base_loaded).
/// `out` must be `size_of_image` bytes. Applies relocations to `loaded_base`.
pub fn load_sections(img: &PeImage, image_file: &[u8], out: &mut [u8], loaded_base: u32) -> Result<(), PeError> {
    // headers
    let hdr = (img.size_of_headers as usize).min(out.len());
    let hdr = hdr.min(image_file.len());
    out[..hdr].copy_from_slice(&image_file[..hdr]);
    for s in &img.sections {
        let dst = s.virtual_address as usize;
        let raw = s.pointer_to_raw_data as usize;
        let n = s.size_of_raw_data as usize;
        if dst + n > out.len() { continue; }
        if raw + n <= image_file.len() { out[dst..dst+n].copy_from_slice(&image_file[raw..raw+n]); }
        // zero-fill virtual_size beyond raw
        let vsize = s.virtual_size as usize;
        let fill_end = (dst + vsize).min(out.len());
        if dst + n < fill_end { for b in &mut out[dst+n..fill_end] { *b = 0; } }
    }
    apply_relocations(img, out, loaded_base)?;
    resolve_imports(img, out)?;
    Ok(())
}

fn out_r32(out: &[u8], off: usize) -> Option<u32> {
    if off + 4 > out.len() { return None; }
    Some(u32::from_le_bytes([out[off], out[off + 1], out[off + 2], out[off + 3]]))
}
fn out_w32(out: &mut [u8], off: usize, v: u32) -> bool {
    if off + 4 > out.len() { return false; }
    out[off..off + 4].copy_from_slice(&v.to_le_bytes());
    true
}
fn cstr_from_rva<'a>(img: &PeImage, out: &'a [u8], rva: u32) -> Option<&'a str> {
    let off = rva_to_off(img, rva)?;
    if off >= out.len() { return None; }
    let mut end = off;
    while end < out.len() && out[end] != 0 { end += 1; if end - off > 256 { return None; } }
    core::str::from_utf8(&out[off..end]).ok()
}

/// Resolve PE32 import directory entries against the kernel Win32 shim.
pub fn resolve_imports(img: &PeImage, out: &mut [u8]) -> Result<(), PeError> {
    let (imp_rva, imp_size) = img.data_directory[IMAGE_DIRECTORY_ENTRY_IMPORT];
    if imp_rva == 0 || imp_size == 0 { return Ok(()); }
    let mut dir_off = rva_to_off(img, imp_rva).unwrap_or(imp_rva as usize);
    let end = dir_off.saturating_add(imp_size as usize).min(out.len());
    while dir_off + 20 <= end {
        let oft = out_r32(out, dir_off).unwrap_or(0);
        let name_rva = out_r32(out, dir_off + 12).unwrap_or(0);
        let iat = out_r32(out, dir_off + 16).unwrap_or(0);
        if oft == 0 && name_rva == 0 && iat == 0 { break; } // null descriptor
        let dll = alloc::string::String::from(cstr_from_rva(img, out, name_rva).unwrap_or(""));
        let mut thunk_rva = if oft != 0 { oft } else { iat };
        let mut iat_rva = iat;
        let mut guard = 0usize;
        while guard < 4096 {
            let thunk = match out_r32(out, rva_to_off(img, thunk_rva).unwrap_or(thunk_rva as usize)) {
                Some(v) => v,
                None => break,
            };
            if thunk == 0 { break; }
            let resolved = if thunk & 0x8000_0000 != 0 {
                // Ordinal import - unsupported in minimal shim.
                0usize
            } else {
                let hint_name_rva = thunk & 0x7FFF_FFFF;
                let hn_off = rva_to_off(img, hint_name_rva).unwrap_or(hint_name_rva as usize);
                let name = if hn_off + 2 < out.len() {
                    let mut nend = hn_off + 2;
                    while nend < out.len() && out[nend] != 0 { nend += 1; if nend - (hn_off + 2) > 256 { break; } }
                    core::str::from_utf8(&out[hn_off + 2..nend]).unwrap_or("")
                } else { "" };
                win32::resolve(&dll, name).unwrap_or(0)
            };
            if resolved != 0 {
                let iat_off = rva_to_off(img, iat_rva).unwrap_or(iat_rva as usize);
                let _ = out_w32(out, iat_off, resolved as u32);
            } else {
                crate::kprintln!("[pe] unresolved import {}!rva={:#x}", dll, thunk);
            }
            thunk_rva = thunk_rva.wrapping_add(4);
            iat_rva = iat_rva.wrapping_add(4);
            guard += 1;
        }
        dir_off += 20;
    }
    Ok(())
}

/// Apply IMAGE_BASE_RELOCATION (DIR_ENTRY_BASERELOC).
pub fn apply_relocations(img: &PeImage, out: &mut [u8], loaded_base: u32) -> Result<(), PeError> {
    let (reloc_rva, reloc_size) = img.data_directory[IMAGE_DIRECTORY_ENTRY_BASERELOC];
    if reloc_rva == 0 || reloc_size == 0 { return Ok(()); }
    let delta = loaded_base.wrapping_sub(img.image_base);
    if delta == 0 { return Ok(()); }
    // relocations in a copied buffer's own section; iterate blocks in `out` at rva
    let base_off = rva_to_off(img, reloc_rva).unwrap_or(reloc_rva as usize);
    let block_src: alloc::vec::Vec<u8> = out[base_off..(base_off + reloc_size as usize).min(out.len())].to_vec();
    let mut p = 0usize;
    while p + 8 <= block_src.len() {
        let page_rva = r32(&block_src, p);
        let block_size = r32(&block_src, p + 4) as usize;
        if block_size < 8 { break; }
        let entries = (block_size - 8) / 2;
        for e in 0..entries {
            let ent = r16(&block_src, p + 8 + e * 2);
            let typ = ent >> 12; let off = (ent & 0xFFF) as usize;
            if typ == IMAGE_REL_BASED_HIGHLOW {
                let rva = page_rva as usize + off;
                if rva + 4 <= out.len() {
                    let cur = r32(out, rva);
                    let v = cur.wrapping_add(delta).to_le_bytes();
                    out[rva..rva+4].copy_from_slice(&v);
                }
            } // ABSOLUTE=0 padding ignored
        }
        p += block_size;
    }
    Ok(())
}

// ---- minimal Win32 shim ---------------------------------------------------

/// Minimal `kernel32` exports for native `.exe`s (resolve imports to these).
pub mod win32 {
    #![allow(non_snake_case)]
    extern "C" fn ExitProcess(code: u32) -> ! { crate::kprintln!("[exe] ExitProcess({})", code); loop { unsafe { core::arch::asm!("hlt"); } } }
    extern "C" fn GetStdHandle(_n: u32) -> u32 { 1 }
    extern "C" fn WriteFile(_h: u32, buf: *const u8, len: u32, written: *mut u32, _o: u32) -> i32 {
        if !buf.is_null() { let s = unsafe { core::slice::from_raw_parts(buf, len as usize) }; if let Ok(t)=core::str::from_utf8(s){ crate::serial::write_str(t); } }
        if !written.is_null() { unsafe { *written = len; } } 1
    }
    pub fn resolve(dll: &str, name: &str) -> Option<usize> {
        match (dll, name) {
            ("kernel32.dll", "ExitProcess") => Some(ExitProcess as *const () as usize),
            ("kernel32.dll", "GetStdHandle") => Some(GetStdHandle as *const () as usize),
            ("kernel32.dll", "WriteFile") => Some(WriteFile as *const () as usize),
            ("KERNEL32.dll", "ExitProcess") => Some(ExitProcess as *const () as usize),
            ("KERNEL32.dll", "GetStdHandle") => Some(GetStdHandle as *const () as usize),
            ("KERNEL32.dll", "WriteFile") => Some(WriteFile as *const () as usize),
            _ => None,
        }
    }
}

// ---- native Goose `.exe` convention ---------------------------------------

/// **Goose native `.exe`**: a PE32 whose entry calls `goose_app_main`.
pub type GooseAppMain = extern "C" fn() -> i32;

/// Load + run a native `.exe` from memory. Returns app's i32 exit code.
/// `scratch` = `size_of_image` writable bytes; `loaded_base` = where to load.
pub fn run_exe(image: &[u8], scratch: &mut [u8], loaded_base: u32) -> Result<i32, PeError> {
    let img = parse(image)?;
    if img.is_pe32_plus { return Err(PeError::Unsupported); } // i386 PE32 only
    let need = img.size_of_image as usize;
    if need > scratch.len() { return Err(PeError::TooLarge); }
    let out = &mut scratch[..need];
    load_sections(&img, image, out, loaded_base)?;
    resolve_imports(&img, out)?;
    apply_relocations(&img, out, loaded_base)?;
    crate::kprintln!("[pe] loaded {} bytes entry={:#x} base={:#x}", need, img.entry_rva, loaded_base);
    let entry = loaded_base.wrapping_add(img.entry_rva) as *const ();
    let f: GooseAppMain = unsafe { core::mem::transmute(entry) };
    let code = f();
    Ok(code)
}
