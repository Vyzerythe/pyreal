//! Pyreal's patch (`PYREAL.md`): the DXIL that DXC compiles, kept in files between runs.
//!
//! Each file is named by a 128-bit hash of everything the compile reads: this crate's version,
//! the compiler, the HLSL, its entry point, the target and the flags. Inside, a mark, the key
//! again, the length and a checksum wrap the DXIL; a file that is not exactly that is compiled
//! again and written over. Nothing here can fail a pipeline: every error compiles as before.

use alloc::{format, vec::Vec};
use core::sync::atomic::{AtomicU32, Ordering};
use std::{fs, path::PathBuf, sync::OnceLock};

/// The folder the files go in ([`set_dir`]); unset, nothing is read or written.
static DIR: OnceLock<PathBuf> = OnceLock::new();
static READ: AtomicU32 = AtomicU32::new(0);
static COMPILED: AtomicU32 = AtomicU32::new(0);

/// The envelope's mark.
const MAGIC: &[u8; 8] = b"PYDXIL01";
/// The envelope: the mark, the key, the DXIL's length and its checksum.
const HEADER: usize = 8 + 16 + 8 + 8;
/// A folder past this is emptied when it is set, so old shaders don't pile up.
const MOST_BYTES: u64 = 256 << 20;

/// Keeps the DXIL in a folder of `dir` named for this crate's version, made if missing. Another
/// version's folders beside it are removed. Set once, before the device is made.
pub fn set_dir(dir: PathBuf) {
    let ours = format!("wgpu-hal-{}", env!("CARGO_PKG_VERSION"));
    if let Ok(entries) = fs::read_dir(&dir) {
        for e in entries.flatten() {
            let name = e.file_name();
            let name = name.to_string_lossy();
            if name.starts_with("wgpu-hal-") && name != ours.as_str() {
                let _ = fs::remove_dir_all(e.path());
            }
        }
    }
    let at = dir.join(ours);
    if size_of(&at) > MOST_BYTES {
        let _ = fs::remove_dir_all(&at);
    }
    if fs::create_dir_all(&at).is_ok() {
        let _ = DIR.set(at);
    }
}

/// How many shaders were read from the files and how many compiled, this run.
pub fn counts() -> (u32, u32) {
    (READ.load(Ordering::Relaxed), COMPILED.load(Ordering::Relaxed))
}

fn size_of(dir: &std::path::Path) -> u64 {
    fs::read_dir(dir).map_or(0, |entries| {
        entries
            .flatten()
            .filter_map(|e| e.metadata().ok())
            .map(|m| m.len())
            .sum()
    })
}

/// The key of a compile from its parts, `None` when no folder is set.
pub(super) fn key(parts: &[&[u8]]) -> Option<[u8; 16]> {
    DIR.get()?;
    let mut a = Fnv::new(0xcbf2_9ce4_8422_2325);
    let mut b = Fnv::new(0x6c62_272e_07bb_0142);
    for p in [env!("CARGO_PKG_VERSION").as_bytes()].iter().chain(parts) {
        for h in [&mut a, &mut b] {
            h.write(&(p.len() as u64).to_le_bytes());
            h.write(p);
        }
    }
    let mut k = [0; 16];
    k[..8].copy_from_slice(&a.0.to_le_bytes());
    k[8..].copy_from_slice(&b.0.to_le_bytes());
    Some(k)
}

fn file(key: &[u8; 16]) -> Option<PathBuf> {
    let name: alloc::string::String = key.iter().map(|b| format!("{b:02x}")).collect();
    Some(DIR.get()?.join(format!("{name}.dxil")))
}

/// The DXIL kept for `key`, when its file is whole.
pub(super) fn load(key: &[u8; 16]) -> Option<Vec<u8>> {
    let bytes = fs::read(file(key)?).ok()?;
    let (head, dxil) = bytes.split_at_checked(HEADER)?;
    let len = u64::from_le_bytes(head[24..32].try_into().ok()?);
    let sum = u64::from_le_bytes(head[32..40].try_into().ok()?);
    if &head[..8] != MAGIC || head[8..24] != key[..] || len != dxil.len() as u64 {
        return None;
    }
    if checksum(dxil) != sum {
        return None;
    }
    READ.fetch_add(1, Ordering::Relaxed);
    Some(dxil.to_vec())
}

/// Keeps `dxil` for `key`: written beside and renamed, so a reader never sees half a file.
pub(super) fn store(key: &[u8; 16], dxil: &[u8]) {
    COMPILED.fetch_add(1, Ordering::Relaxed);
    let Some(path) = file(key) else {
        return;
    };
    let mut out = Vec::with_capacity(HEADER + dxil.len());
    out.extend_from_slice(MAGIC);
    out.extend_from_slice(key);
    out.extend_from_slice(&(dxil.len() as u64).to_le_bytes());
    out.extend_from_slice(&checksum(dxil).to_le_bytes());
    out.extend_from_slice(dxil);
    let temp = path.with_extension(format!("{}.part", std::process::id()));
    if fs::write(&temp, &out).is_err() || fs::rename(&temp, &path).is_err() {
        let _ = fs::remove_file(&temp);
    }
}

fn checksum(bytes: &[u8]) -> u64 {
    let mut h = Fnv::new(0x84222325_cbf29ce4);
    h.write(bytes);
    h.0
}

/// FNV-1a, 64 bits, from a chosen start.
struct Fnv(u64);

impl Fnv {
    fn new(start: u64) -> Self {
        Self(start)
    }

    fn write(&mut self, bytes: &[u8]) {
        for &b in bytes {
            self.0 = (self.0 ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3);
        }
    }
}
