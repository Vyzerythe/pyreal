//! The art pack a world's server serves: its status document names it as
//! `"art_pack":{"path":"/art-pack","bytes":<size>,"sha256":"<hex>"}`, the path on the status's own
//! address (Empyrean's `server.art_pack_path`). The client keeps it in the per-user cache, one
//! folder for each server (`art-packs/<host>-<port>`), the file named by its hash, and fetches it
//! again only when the size or hash the status names changes. A pack past [`LARGEST`](crate::served_pack::LARGEST), or a
//! download that is not the size and hash named, is refused with a line in the log, and the world
//! is drawn with the base pack alone. The host draws it over the base pack for that world only,
//! as a pack other than the built-in one, so it gives creatures nothing.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use sha2::{Digest, Sha256};

/// The largest art pack a world may serve.
pub const LARGEST: u64 = 512 << 20;

/// A way to fetch a URL's bytes, at most the given count (more is an error), given by the host.
pub type FetchBytes = Arc<dyn Fn(&str, u64) -> Result<Vec<u8>, String> + Send + Sync>;

/// The art pack a world's status names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServedPack {
    pub url: String,
    pub bytes: u64,
    /// Its SHA-256, lowercase hex.
    pub sha256: String,
}

/// Where a world's art pack stands.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum PackState {
    /// Its status is being read, or its pack fetched.
    #[default]
    Asking,
    /// It serves none.
    None,
    /// Checked and kept at `path`.
    Ready { path: PathBuf, sha256: String },
    /// Refused, and why.
    Refused(String),
}

/// The art pack of the world last started, by its server's address ([`crate::world_overlay::address_key`]).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct WorldPack {
    pub world: String,
    pub state: PackState,
}

/// The art pack `status`, the status document read from `status_url`, names: `None` when it
/// names none, or names it as anything but a path on the status's own address with a size and a
/// SHA-256.
#[must_use]
pub fn offer(status_url: &str, status: &str) -> Option<ServedPack> {
    let origin = crate::published::origin(status_url)?;
    let v: serde_json::Value = serde_json::from_str(status).ok()?;
    let pack = v.get("art_pack")?;
    let path = pack.get("path")?.as_str().filter(|p| {
        p.starts_with('/')
            && !p.starts_with("//")
            && !p.contains(|c: char| c == '\\' || c.is_whitespace() || c.is_control())
    })?;
    let sha256 = pack.get("sha256")?.as_str().filter(|h| {
        h.len() == 64
            && h.bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    })?;
    Some(ServedPack {
        url: format!("{origin}{path}"),
        bytes: pack.get("bytes")?.as_u64()?,
        sha256: sha256.to_owned(),
    })
}

/// The folder in the per-user cache `cache` that keeps the art pack of the server at `host`:`port`.
#[must_use]
pub fn folder(cache: &Path, host: &str, port: u32) -> PathBuf {
    cache
        .join("art-packs")
        .join(crate::world_overlay::folder_name(host, port))
}

/// The file `offer` is kept as in `folder`.
#[must_use]
pub fn kept_file(folder: &Path, offer: &ServedPack) -> PathBuf {
    folder.join(format!("{}.dat", &offer.sha256[..16]))
}

fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// `offer` kept in `folder`: the file already there when it is the size and hash named, else
/// fetched with `fetch`, checked, and kept in place of any other this server served.
///
/// # Errors
/// Why the pack is refused, as the log says it.
pub fn obtain(offer: &ServedPack, folder: &Path, fetch: &FetchBytes) -> Result<PathBuf, String> {
    if offer.bytes > LARGEST {
        return Err(format!(
            "it is {} MB, and a world's art pack may be at most {} MB",
            offer.bytes >> 20,
            LARGEST >> 20
        ));
    }
    let kept = kept_file(folder, offer);
    if let Ok(bytes) = std::fs::read(&kept) {
        if bytes.len() as u64 == offer.bytes && sha256_hex(&bytes) == offer.sha256 {
            return Ok(kept);
        }
    }
    let bytes = fetch(&offer.url, offer.bytes)?;
    if bytes.len() as u64 != offer.bytes {
        return Err(format!(
            "{} sent {} bytes, and the world's status named {}",
            offer.url,
            bytes.len(),
            offer.bytes
        ));
    }
    if sha256_hex(&bytes) != offer.sha256 {
        return Err(format!(
            "what {} sent is not the pack the world's status named",
            offer.url
        ));
    }
    std::fs::create_dir_all(folder).map_err(|e| format!("{}: {e}", folder.display()))?;
    let part = folder.join("download.part");
    std::fs::write(&part, &bytes).map_err(|e| format!("{}: {e}", part.display()))?;
    std::fs::rename(&part, &kept).map_err(|e| format!("{}: {e}", kept.display()))?;
    // The packs this server served before; one still open stays until next time.
    if let Ok(entries) = std::fs::read_dir(folder) {
        for e in entries.filter_map(Result::ok) {
            let p = e.path();
            if p != kept && p.extension().is_some_and(|x| x == "dat") {
                let _ = std::fs::remove_file(p);
            }
        }
    }
    Ok(kept)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    const STATUS: &str = "http://127.0.0.1:9100/status";

    fn status(pack: &str) -> String {
        format!(r#"{{"world_name":"W","places":"/places","art_pack":{pack}}}"#)
    }

    fn named(bytes: &[u8]) -> String {
        format!(
            r#"{{"path":"/art-pack","bytes":{},"sha256":"{}"}}"#,
            bytes.len(),
            sha256_hex(bytes)
        )
    }

    #[test]
    fn the_status_names_the_pack_on_its_own_address_with_its_size_and_hash() {
        let got = offer(STATUS, &status(&named(b"pack"))).expect("named");
        assert_eq!(got.url, "http://127.0.0.1:9100/art-pack");
        assert_eq!(got.bytes, 4);
        assert_eq!(got.sha256, sha256_hex(b"pack"));
        assert_eq!(offer(STATUS, &status("null")), None);
        assert_eq!(offer(STATUS, r#"{"world_name":"W"}"#), None);
        let elsewhere = named(b"pack").replace("/art-pack", "//elsewhere.example/x");
        assert_eq!(offer(STATUS, &status(&elsewhere)), None);
        let unhashed = named(b"pack").replace(&sha256_hex(b"pack"), "abc");
        assert_eq!(offer(STATUS, &status(&unhashed)), None);
        assert_eq!(offer("file:///status", &status(&named(b"pack"))), None);
    }

    fn scratch(name: &str) -> PathBuf {
        let d =
            std::env::temp_dir().join(format!("pyreal-served-pack-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    fn server(body: &'static [u8]) -> (FetchBytes, Arc<Mutex<u32>>) {
        let asked = Arc::new(Mutex::new(0));
        let a = Arc::clone(&asked);
        let fetch: FetchBytes = Arc::new(move |_url: &str, most: u64| {
            *a.lock().unwrap() += 1;
            if body.len() as u64 > most {
                return Err("larger than named".to_owned());
            }
            Ok(body.to_vec())
        });
        (fetch, asked)
    }

    #[test]
    fn a_pack_is_fetched_once_and_again_only_when_it_changes() {
        let dir = scratch("once");
        let (fetch, asked) = server(b"one");
        let one = offer(STATUS, &status(&named(b"one"))).unwrap();
        let path = obtain(&one, &dir, &fetch).expect("taken");
        assert_eq!(std::fs::read(&path).unwrap(), b"one");
        assert_eq!(obtain(&one, &dir, &fetch).unwrap(), path);
        assert_eq!(*asked.lock().unwrap(), 1, "kept, not fetched again");
        let (fetch, asked) = server(b"two!");
        let two = offer(STATUS, &status(&named(b"two!"))).unwrap();
        let again = obtain(&two, &dir, &fetch).expect("taken");
        assert_eq!(*asked.lock().unwrap(), 1);
        assert_ne!(again, path);
        assert!(!path.exists(), "the old pack is gone");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_pack_not_as_named_or_too_large_is_refused_and_nothing_kept() {
        let dir = scratch("refused");
        let (fetch, _) = server(b"tampered");
        let mut one = offer(STATUS, &status(&named(b"original"))).unwrap();
        let e = obtain(&one, &dir, &fetch).unwrap_err();
        assert!(e.contains("is not the pack"), "{e}");
        one.bytes = 3;
        assert!(obtain(&one, &dir, &fetch).is_err(), "longer than named");
        assert!(!dir.exists(), "nothing kept");
        one.bytes = LARGEST + 1;
        let e = obtain(&one, &dir, &fetch).unwrap_err();
        assert!(e.contains("at most 512 MB"), "{e}");
    }

    #[test]
    fn each_server_keeps_its_own_pack() {
        let cache = Path::new("/cache");
        assert_ne!(
            folder(cache, "127.0.0.1", 9000),
            folder(cache, "127.0.0.1", 9010)
        );
        assert_eq!(
            folder(cache, "127.0.0.1", 9000),
            Path::new("/cache/art-packs/127.0.0.1-9000")
        );
    }
}
