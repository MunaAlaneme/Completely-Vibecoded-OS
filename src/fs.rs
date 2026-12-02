//! **Better filesystem**: VFS + read/write **RAMFS** + `.exe` discovery +
//! FAT32 layout read stub. Hierarchical paths, `/`, `/apps`, `/system`, `/home`.

#![allow(dead_code)]

extern crate alloc;
use alloc::string::String;
use alloc::vec::Vec;
use alloc::string::ToString;

#[derive(Clone, Copy, PartialEq)]
pub enum FileType { Regular, Directory, Executable, Symlink }

pub struct Inode {
    pub name: String,
    pub parent: usize,           // parent dir inode index, usize::MAX = root
    pub kind: FileType,
    pub data: Vec<u8>,           // file contents
    pub children: Vec<usize>,    // dir entries
    pub mode: u16,
    pub size: u64,
}

impl Inode {
    fn new(name: &str, parent: usize, kind: FileType) -> Inode {
        Inode { name: name.to_string(), parent, kind, data: Vec::new(), children: Vec::new(), mode: if kind==FileType::Directory{0o755}else{0o644}, size: 0 }
    }
}

/// **RAMFS**: in-memory, read/write filesystem. `no_std` + `alloc`.
pub struct RamFs {
    inodes: Vec<Inode>,
}

pub const ROOT: usize = 0;

impl RamFs {
    pub fn new() -> RamFs {
        let mut root = Inode::new("", usize::MAX, FileType::Directory);
        root.mode = 0o755;
        RamFs { inodes: alloc::vec![root] }
    }

    fn split(path: &str) -> Vec<&str> {
        path.split('/').filter(|p| !p.is_empty() && *p != ".").collect()
    }

    fn find_child(&self, dir: usize, name: &str) -> Option<usize> {
        self.inodes[dir].children.iter().copied().find(|&i| self.inodes[i].name == name)
    }

    /// Resolve a path to an inode index.
    pub fn resolve(&self, path: &str) -> Option<usize> {
        let mut cur = ROOT;
        for comp in Self::split(path) {
            if comp == ".." { let p = self.inodes[cur].parent; cur = if p==usize::MAX {ROOT}else{p}; continue; }
            cur = self.find_child(cur, comp)?;
        }
        Some(cur)
    }

    fn ensure_parent(&mut self, path: &str) -> Option<(usize, String)> {
        let parts = Self::split(path);
        if parts.is_empty() { return None; }
        let name = parts[parts.len()-1].to_string();
        let parent_path = if parts.len() == 1 { String::new() } else { parts[..parts.len()-1].join("/") };
        let parent = self.resolve(if parent_path.is_empty() {"/"} else {&parent_path})?;
        if self.inodes[parent].kind != FileType::Directory { return None; }
        Some((parent, name))
    }

    pub fn mkdir(&mut self, path: &str) -> Result<usize, FsError> {
        let (parent, name) = self.ensure_parent(path).ok_or(FsError::NotFound)?;
        if self.find_child(parent, &name).is_some() { return Err(FsError::Exists); }
        let idx = self.inodes.len();
        let mut ino = Inode::new(&name, parent, FileType::Directory);
        ino.mode = 0o755;
        self.inodes.push(ino);
        self.inodes[parent].children.push(idx);
        bump_gen();
        Ok(idx)
    }

    pub fn create(&mut self, path: &str, kind: FileType) -> Result<usize, FsError> {
        let (parent, name) = self.ensure_parent(path).ok_or(FsError::NotFound)?;
        if self.find_child(parent, &name).is_some() { return Err(FsError::Exists); }
        let idx = self.inodes.len();
        self.inodes.push(Inode::new(&name, parent, kind));
        self.inodes[parent].children.push(idx);
        bump_gen();
        Ok(idx)
    }

    pub fn write_file(&mut self, path: &str, data: &[u8]) -> Result<(), FsError> {
        let idx = match self.resolve(path) {
            Some(i) => i,
            None => self.create(path, FileType::Regular)?,
        };
        if self.inodes[idx].kind == FileType::Directory { return Err(FsError::IsDir); }
        self.inodes[idx].data.clear();
        self.inodes[idx].data.extend_from_slice(data);
        self.inodes[idx].size = data.len() as u64;
        bump_gen();
        Ok(())
    }

    pub fn append(&mut self, path: &str, data: &[u8]) -> Result<(), FsError> {
        let idx = self.resolve(path).ok_or(FsError::NotFound)?;
        if self.inodes[idx].kind == FileType::Directory { return Err(FsError::IsDir); }
        self.inodes[idx].data.extend_from_slice(data);
        self.inodes[idx].size = self.inodes[idx].data.len() as u64;
        bump_gen();
        Ok(())
    }

    pub fn read_file(&self, path: &str) -> Result<Vec<u8>, FsError> {
        let idx = self.resolve(path).ok_or(FsError::NotFound)?;
        if self.inodes[idx].kind == FileType::Directory { return Err(FsError::IsDir); }
        Ok(self.inodes[idx].data.clone())
    }

    pub fn list(&self, path: &str) -> Result<Vec<String>, FsError> {
        let idx = self.resolve(path).ok_or(FsError::NotFound)?;
        if self.inodes[idx].kind != FileType::Directory { return Err(FsError::NotDir); }
        Ok(self.inodes[idx].children.iter().map(|&i| self.inodes[i].name.clone()).collect())
    }

    pub fn remove(&mut self, path: &str) -> Result<(), FsError> {
        let idx = self.resolve(path).ok_or(FsError::NotFound)?;
        if idx == ROOT { return Err(FsError::NotPermitted); }
        let parent = self.inodes[idx].parent;
        if let Some(pos) = self.inodes[parent].children.iter().position(|&i| i==idx) { self.inodes[parent].children.remove(pos); }
        self.inodes[idx].name.clear(); self.inodes[idx].children.clear(); self.inodes[idx].data.clear();
        Ok(())
    }

    pub fn exists(&self, path: &str) -> bool { self.resolve(path).is_some() }
    pub fn size(&self, path: &str) -> Option<u64> { self.resolve(path).map(|i| self.inodes[i].size) }

    pub fn is_dir(&self, path: &str) -> bool {
        self.resolve(path).map(|i| self.inodes[i].kind == FileType::Directory).unwrap_or(false)
    }

    pub fn stat(&self, path: &str) -> Result<(FileType, u64), FsError> {
        let idx = self.resolve(path).ok_or(FsError::NotFound)?;
        Ok((self.inodes[idx].kind, self.inodes[idx].size))
    }

    pub fn mkdir_p(&mut self, path: &str) -> Result<(), FsError> {
        let parts = Self::split(path);
        let mut cur = String::from("/");
        for p in parts {
            if cur == "/" { cur = alloc::format!("/{}", p); } else { cur = alloc::format!("{}/{}", cur, p); }
            if self.resolve(&cur).is_none() {
                self.mkdir(&cur)?;
            } else if !self.is_dir(&cur) {
                return Err(FsError::NotDir);
            }
        }
        Ok(())
    }

    pub fn copy_file(&mut self, src: &str, dst: &str) -> Result<(), FsError> {
        let data = self.read_file(src)?;
        self.write_file(dst, &data)
    }

    pub fn rename(&mut self, src: &str, dst: &str) -> Result<(), FsError> {
        let src_idx = self.resolve(src).ok_or(FsError::NotFound)?;
        if src_idx == ROOT { return Err(FsError::NotPermitted); }
        let (dst_parent, dst_name) = self.ensure_parent(dst).ok_or(FsError::NotFound)?;
        if self.find_child(dst_parent, &dst_name).is_some() { return Err(FsError::Exists); }
        let old_parent = self.inodes[src_idx].parent;
        if let Some(pos) = self.inodes[old_parent].children.iter().position(|&i| i==src_idx) {
            self.inodes[old_parent].children.remove(pos);
        }
        self.inodes[src_idx].name = dst_name;
        self.inodes[src_idx].parent = dst_parent;
        self.inodes[dst_parent].children.push(src_idx);
        bump_gen();
        Ok(())
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum FsError { NotFound, Exists, IsDir, NotDir, NotPermitted, NoSpace, BadPath, NotSupported }

// ---- global VFS -----------------------------------------------------------

static mut VFS: Option<RamFs> = None;
static mut FS_GEN: u64 = 0;

#[inline]
fn bump_gen() { unsafe { FS_GEN = FS_GEN.wrapping_add(1); } }
pub fn generation() -> u64 { unsafe { FS_GEN } }

pub fn init() {
    let mut fs = RamFs::new();
    let _ = fs.mkdir("/system"); let _ = fs.mkdir("/apps"); let _ = fs.mkdir("/home"); let _ = fs.mkdir("/tmp");
    // Tiny Core-style extension store (minimal core + on-demand apps).
    let _ = fs.mkdir("/tce"); let _ = fs.mkdir("/tce/optional"); let _ = fs.mkdir("/tce/ondemand");
    let _ = fs.write_file("/tce/ondemand/browser", b"app=BROWSER\n");
    let _ = fs.write_file("/tce/ondemand/calculator", b"app=CALC\n");
    let _ = fs.write_file("/system/kernel.elf", b"goose-os kernel");
    let _ = fs.write_file("/apps/README.md", b"Goose OS apps. Put .exe here.");
    let _ = fs.write_file("/home/welcome.txt", b"Welcome to Completely Vibecoded OS!\nC++ + .exe + RAMFS.\n");
    unsafe { VFS = Some(fs); }
}

pub fn vfs() -> &'static RamFs { unsafe { (*core::ptr::addr_of!(VFS)).as_ref().unwrap() } }
pub fn vfs_mut() -> &'static mut RamFs { unsafe { (*core::ptr::addr_of_mut!(VFS)).as_mut().unwrap() } }

pub fn selftest() -> String {
    let mut ok = alloc::string::String::new();
    let wrote: bool; let read_back: bool; let listed: bool;
    {
        let f = vfs_mut();
        wrote = f.write_file("/tmp/hello.txt", b"hello fs").is_ok();
        read_back = f.read_file("/tmp/hello.txt").map(|d| d == b"hello fs").unwrap_or(false);
        listed = f.list("/tmp").map(|l| l.iter().any(|n| n=="hello.txt")).unwrap_or(false);
    }
    ok.push_str(alloc::format!("VFS+RAMFS: write={} read={} list={} apps={}", wrote, read_back, listed, vfs().list("/apps").map(|l|l.len()).unwrap_or(0)).as_str());
    ok
}

// ---- FAT32 (read layout; stub) --------------------------------------------

pub const FAT32_BPB_OFF: usize = 11;
pub fn fat32_is_boot_sector(sector: &[u8]) -> bool {
    sector.len() >= 512 && sector[510]==0x55 && sector[511]==0xAA
}
pub fn fat32_bytes_per_sector(sector: &[u8]) -> u16 { u16::from_le_bytes([sector[11], sector[12]]) }
pub fn fat32_sectors_per_cluster(sector: &[u8]) -> u8 { sector[13] }
