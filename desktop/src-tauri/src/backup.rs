//! Backups for the desktop app (stage 7.3f; Electron's `backup.js`). A backup is one folder, "GTM Engineers backup
//! <YYYY-MM-DD HHmm>". Version 2 (security plan item 16) holds:
//!   data.enc       the database copy and the uploaded files, one archive, encrypted (AES-256-GCM in 64 KiB chunks,
//!                  each numbered and the last one marked, so nothing can be cut, reordered or swapped)
//!   secrets.enc    the sealing secrets and database password, encrypted
//!   manifest.json  what it is, when it was made, the Postgres version, a fingerprint of the secrets, the key settings
//! Both encrypted files use keys made from the backup code with scrypt (N=2^17, r=8, p=1) and then HKDF, one key each,
//! tied to this backup (its id, date, Postgres version and fingerprint are authenticated). New codes are 28 letters
//! (~139 bits); a code made before stays as it was, so nobody is locked out of backups made with it.
//! Version 1 backups (db/ and files/ as plain folders, only the secrets encrypted) still restore. A restore accepts only
//! paths under db/ and files/ (no "..", no absolute paths, no links) and stops at limits on entries, sizes and depth.
//! The database is copied as files with Postgres's own online-backup functions; a temporary replication slot keeps the
//! WAL the copy needs until it is copied too. That copy restores onto the same Postgres major version only (checked
//! before anything changes). Beside it, `dump.enc` holds a portable copy made by the bundled pg_dump (`pgtools.rs`,
//! never one on the PATH), sealed the same way with its own key; it is test-read with the bundled pg_restore, and a
//! restore onto another Postgres major version loads it into a fresh database instead. The backup code is made once and kept in the
//! keychain (`keys.rs`); restoring on the same computer needs no code.

use aes_gcm::aead::{Aead, KeyInit, Payload};
use aes_gcm::{Aes256Gcm, Nonce};
use base64::{Engine, engine::general_purpose::STANDARD as B64};
use hkdf::Hkdf;
use hmac::{Hmac, Mac};
use serde_json::{Value, json};
use sha2::Sha256;
use sqlx::Connection;
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

pub const PREFIX: &str = "GTM Engineers backup ";
const KIND: &str = "gtm-engineers-backup";
const DAY_SECS: i64 = 24 * 3600;
const ALPHABET: &[u8] = b"ABCDEFGHJKMNPQRSTUVWXYZ23456789"; // no 0/O, 1/I/L
/// Letters in a new backup code: 28 × log2(31) ≈ 139 bits (was 20).
const CODE_LEN: usize = 28;
static BUSY: AtomicBool = AtomicBool::new(false);

pub fn is_busy() -> bool {
    BUSY.load(Ordering::SeqCst)
}

fn rand(n: usize) -> Vec<u8> {
    let mut b = vec![0u8; n];
    // A backup is never sealed with a missing random number: no random source means no backup.
    if getrandom::fill(&mut b).is_err() {
        panic!("no random numbers on this computer");
    }
    b
}

fn normal(code: &str) -> String {
    code.to_uppercase()
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .collect()
}

fn new_code() -> String {
    let mut s = String::new();
    // Rejection sampling, so each letter is equally likely (JS crypto.randomInt).
    while s.len() < CODE_LEN {
        for b in rand(32) {
            if usize::from(b) < 256 - 256 % ALPHABET.len() && s.len() < CODE_LEN {
                s.push(ALPHABET[usize::from(b) % ALPHABET.len()] as char);
            }
        }
    }
    s.as_bytes()
        .chunks(4)
        .map(|c| String::from_utf8_lossy(c).into_owned())
        .collect::<Vec<_>>()
        .join("-")
}

/// This computer's backup code: made on first use, then kept in the data folder (this user only).
pub fn code(data: &Path) -> Result<String, String> {
    if let Some(c) =
        crate::keys::get(data, "backup_code").and_then(|v| v.as_str().map(str::to_owned))
    {
        return Ok(c);
    }
    let c = new_code();
    // Never hand out a code that wasn't kept: backups made with it couldn't be opened later.
    crate::keys::set(data, "backup_code", serde_json::json!(c))?;
    Ok(c)
}

fn write_private(file: &Path, bytes: &[u8]) -> Result<(), String> {
    fs::write(file, bytes).map_err(|e| format!("{}: {e}", file.display()))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(file, fs::Permissions::from_mode(0o600));
    }
    Ok(())
}

/// A one-way fingerprint, so a restore can tell whether the backup's secrets are the ones this computer already has
/// (Node: HMAC-SHA256 keyed "gtm-backup-secrets" over the sorted [key, value] pairs as JSON, first 32 hex).
pub fn fingerprint(s: &Value) -> String {
    let mut pairs: Vec<(String, Value)> = s
        .as_object()
        .map(|o| o.iter().map(|(k, v)| (k.clone(), v.clone())).collect())
        .unwrap_or_default();
    pairs.sort_by(|a, b| a.0.cmp(&b.0));
    let arr: Vec<Value> = pairs.into_iter().map(|(k, v)| json!([k, v])).collect();
    let mut m =
        <Hmac<Sha256> as Mac>::new_from_slice(b"gtm-backup-secrets").expect("any key length");
    m.update(serde_json::to_string(&arr).unwrap_or_default().as_bytes());
    m.finalize()
        .into_bytes()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect::<String>()[..32]
        .to_owned()
}

fn key(code: &str, salt: &[u8], log_n: u8, r: u32, p: u32) -> Result<[u8; 32], String> {
    // Settings come from the backup folder: bounded, so a planted manifest can't ask for gigabytes of memory.
    if log_n > 20 || !(1..=16).contains(&r) || !(1..=4).contains(&p) {
        return Err("That backup's key settings aren't ones this app makes".into());
    }
    let params = scrypt::Params::new(log_n, r, p, 32).map_err(|e| e.to_string())?;
    let mut k = [0u8; 32];
    scrypt::scrypt(normal(code).as_bytes(), salt, &params, &mut k).map_err(|e| e.to_string())?;
    Ok(k)
}

// ---- Version 2: everything encrypted ----

// Tests use a cheap setting (debug builds run scrypt slowly); real backups N=2^17.
const V2_LOG_N: u8 = if cfg!(test) { 10 } else { 17 };
const CHUNK: usize = 64 * 1024;
const MAGIC: &[u8; 8] = b"GTMBK2\0\0";

/// What the two keys of a v2 backup are tied to.
struct V2 {
    secrets: [u8; 32],
    data: [u8; 32],
    dump: [u8; 32],
    aad: String,
}

/// The two sealed archives of a backup: the database copy and files (`data.enc`), and the portable copy (`dump.enc`).
/// Each has its own key and label, so a chunk of one can never be read as the other.
#[derive(Clone, Copy, PartialEq)]
enum Part {
    Data,
    Dump,
}

impl Part {
    fn label(self) -> &'static str {
        match self {
            Part::Data => "data",
            Part::Dump => "dump",
        }
    }
}

const DUMP_FILE: &str = "dump.enc";
const DUMP_ENTRY: &str = "dump/pipeline.dump";

impl V2 {
    fn new(code: &str, m: &Value) -> Result<V2, String> {
        let wrong = || "That backup code doesn't match this backup".to_owned();
        let kdf = &m["kdf"];
        if kdf["name"] != "scrypt" {
            return Err("That backup uses key settings this app doesn't know".into());
        }
        let n = kdf["N"].as_u64().unwrap_or(0);
        if !n.is_power_of_two() {
            return Err(wrong());
        }
        let salt = B64
            .decode(kdf["salt"].as_str().unwrap_or_default())
            .map_err(|_| wrong())?;
        let id = m["id"].as_str().unwrap_or_default();
        if salt.len() < 16 || id.is_empty() {
            return Err(wrong());
        }
        let master = key(
            code,
            &salt,
            n.trailing_zeros() as u8,
            kdf["r"].as_u64().unwrap_or(0) as u32,
            kdf["p"].as_u64().unwrap_or(0) as u32,
        )?;
        let hk = Hkdf::<Sha256>::new(Some(id.as_bytes()), &master);
        let (mut secrets, mut data, mut dump) = ([0u8; 32], [0u8; 32], [0u8; 32]);
        hk.expand(b"gtm-backup-v2/secrets", &mut secrets)
            .map_err(|e| e.to_string())?;
        hk.expand(b"gtm-backup-v2/data", &mut data)
            .map_err(|e| e.to_string())?;
        hk.expand(b"gtm-backup-v2/dump", &mut dump)
            .map_err(|e| e.to_string())?;
        let aad = format!(
            "gtm-backup-v2|{id}|{}|{}|{}",
            m["made"].as_str().unwrap_or_default(),
            m["pg"].as_str().unwrap_or_default(),
            m["secrets"].as_str().unwrap_or_default()
        );
        Ok(V2 {
            secrets,
            data,
            dump,
            aad,
        })
    }

    fn seal_secrets(&self, obj: &Value) -> Result<Value, String> {
        let iv = rand(12);
        let mut out = Aes256Gcm::new_from_slice(&self.secrets)
            .map_err(|e| e.to_string())?
            .encrypt(
                Nonce::from_slice(&iv),
                Payload {
                    msg: obj.to_string().as_bytes(),
                    aad: format!("{}|secrets", self.aad).as_bytes(),
                },
            )
            .map_err(|e| e.to_string())?;
        let tag = out.split_off(out.len() - 16);
        Ok(json!({ "v": 2, "iv": B64.encode(iv), "tag": B64.encode(tag), "data": B64.encode(out) }))
    }

    fn open_secrets(&self, sealed: &Value) -> Result<Value, String> {
        let wrong = || "That backup code doesn't match this backup".to_owned();
        let b = |k: &str| {
            B64.decode(sealed[k].as_str().unwrap_or_default())
                .map_err(|_| wrong())
        };
        let (iv, mut msg) = (b("iv")?, b("data")?);
        msg.extend(b("tag")?);
        if iv.len() != 12 || sealed["v"] != 2 {
            return Err(wrong());
        }
        let plain = Aes256Gcm::new_from_slice(&self.secrets)
            .map_err(|e| e.to_string())?
            .decrypt(
                Nonce::from_slice(&iv),
                Payload {
                    msg: &msg,
                    aad: format!("{}|secrets", self.aad).as_bytes(),
                },
            )
            .map_err(|_| wrong())?;
        serde_json::from_slice(&plain).map_err(|_| wrong())
    }

    fn cipher(&self, part: Part) -> Result<Aes256Gcm, String> {
        let k = match part {
            Part::Data => &self.data,
            Part::Dump => &self.dump,
        };
        Aes256Gcm::new_from_slice(k).map_err(|e| e.to_string())
    }
}

/// A fresh v2 manifest (the keys depend on it, so it's made first).
fn new_manifest(made: &str, pg: &str, secrets: &Value) -> Value {
    json!({
        "kind": KIND, "version": 2, "made": made, "pg": pg, "database": "pgdata", "secrets": fingerprint(secrets),
        "id": B64.encode(rand(16)),
        "kdf": { "name": "scrypt", "N": 1u64 << V2_LOG_N, "r": 8, "p": 1, "salt": B64.encode(rand(16)) },
        "data": "data.enc", "chunk": CHUNK,
    })
}

fn chunk_nonce(prefix: &[u8], n: u32, last: bool) -> [u8; 12] {
    let mut iv = [0u8; 12];
    iv[..7].copy_from_slice(prefix);
    iv[7..11].copy_from_slice(&n.to_be_bytes());
    iv[11] = u8::from(last);
    iv
}

/// The encrypted archive being written: records (`D` folder, `F` file in pieces, `E` end) cut into sealed chunks.
pub(crate) struct Archive {
    out: std::io::BufWriter<fs::File>,
    cipher: Aes256Gcm,
    aad: Vec<u8>,
    prefix: Vec<u8>,
    n: u32,
    buf: Vec<u8>,
}

impl Archive {
    fn create(path: &Path, v2: &V2) -> Result<Archive, String> {
        Archive::create_part(path, v2, Part::Data)
    }
    fn create_part(path: &Path, v2: &V2, part: Part) -> Result<Archive, String> {
        let f = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(path)
            .map_err(|e| format!("{}: {e}", path.display()))?;
        let mut out = std::io::BufWriter::new(f);
        let prefix = rand(7);
        out.write_all(MAGIC).map_err(|e| e.to_string())?;
        out.write_all(&prefix).map_err(|e| e.to_string())?;
        Ok(Archive {
            out,
            cipher: v2.cipher(part)?,
            aad: format!("{}|{}", v2.aad, part.label()).into_bytes(),
            prefix,
            n: 0,
            buf: Vec::with_capacity(CHUNK),
        })
    }
    fn emit(&mut self, last: bool) -> Result<(), String> {
        let take = self.buf.len().min(CHUNK);
        let piece: Vec<u8> = self.buf.drain(..take).collect();
        let iv = chunk_nonce(&self.prefix, self.n, last);
        let ct = self
            .cipher
            .encrypt(
                Nonce::from_slice(&iv),
                Payload {
                    msg: &piece,
                    aad: &self.aad,
                },
            )
            .map_err(|e| e.to_string())?;
        self.out
            .write_all(&(ct.len() as u32).to_be_bytes())
            .map_err(|e| e.to_string())?;
        self.out.write_all(&ct).map_err(|e| e.to_string())?;
        self.n = self.n.checked_add(1).ok_or("That backup is too big")?;
        Ok(())
    }
    fn put(&mut self, b: &[u8]) -> Result<(), String> {
        self.buf.extend_from_slice(b);
        while self.buf.len() > CHUNK {
            self.emit(false)?;
        }
        Ok(())
    }
    fn head(&mut self, kind: u8, rel: &str) -> Result<(), String> {
        let p = rel.as_bytes();
        let len = u16::try_from(p.len()).map_err(|_| format!("{rel}: name too long"))?;
        self.put(&[kind])?;
        self.put(&len.to_be_bytes())?;
        self.put(p)
    }
    fn dir(&mut self, rel: &str) -> Result<(), String> {
        self.head(b'D', rel)
    }
    fn bytes(&mut self, rel: &str, b: &[u8]) -> Result<(), String> {
        self.head(b'F', rel)?;
        for piece in b.chunks(CHUNK) {
            self.put(&(piece.len() as u32).to_be_bytes())?;
            self.put(piece)?;
        }
        self.put(&0u32.to_be_bytes())
    }
    /// A file as it is now (it may change while it's read: the database replays its WAL). Ok(false) = gone.
    fn file(&mut self, rel: &str, src: &Path) -> Result<bool, String> {
        let mut f = match fs::File::open(src) {
            Ok(f) => f,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(false),
            Err(e) => return Err(format!("{}: {e}", src.display())),
        };
        self.head(b'F', rel)?;
        let mut b = vec![0u8; CHUNK];
        loop {
            let n = f
                .read(&mut b)
                .map_err(|e| format!("{}: {e}", src.display()))?;
            if n == 0 {
                break;
            }
            self.put(&(n as u32).to_be_bytes())?;
            self.put(&b[..n])?;
        }
        self.put(&0u32.to_be_bytes())?;
        Ok(true)
    }
    fn finish(mut self) -> Result<(), String> {
        self.put(b"E")?;
        self.emit(true)?;
        self.out.flush().map_err(|e| e.to_string())?;
        self.out.get_ref().sync_all().map_err(|e| e.to_string())
    }
}

/// What a restore accepts.
#[derive(Clone, Copy)]
pub(crate) struct Limits {
    pub entries: u64,
    pub total: u64,
    pub file: u64,
    pub path: usize,
    pub depth: usize,
}
impl Default for Limits {
    fn default() -> Self {
        Limits {
            entries: 5_000_000,
            total: 2 << 40,
            file: 256 << 30,
            path: 1024,
            depth: 64,
        }
    }
}

/// A restore path: `db/…` or `files/…`, plain names only. Ok((top, rest)).
fn safe_path<'a>(rel: &'a str, lim: &Limits) -> Result<(&'a str, Vec<&'a str>), String> {
    let bad = || format!("That backup holds a path this app won't write: {rel:?}");
    if rel.len() > lim.path || rel.contains('\\') || rel.contains('\0') || rel.contains(':') {
        return Err(bad());
    }
    let parts: Vec<&str> = rel.split('/').collect();
    if parts.len() > lim.depth
        || parts
            .iter()
            .any(|p| p.is_empty() || *p == "." || *p == "..")
    {
        return Err(bad());
    }
    match parts[0] {
        "db" | "files" => Ok((parts[0], parts[1..].to_vec())),
        _ => Err(bad()),
    }
}

/// Reads the sealed chunks back, checking each in order and that the last one is there.
struct Unpack<R: Read> {
    src: R,
    cipher: Aes256Gcm,
    aad: Vec<u8>,
    prefix: [u8; 7],
    n: u32,
    buf: Vec<u8>,
    pos: usize,
    done: bool,
}

impl<R: Read> Unpack<R> {
    fn new(src: R, v2: &V2) -> Result<Self, String> {
        Unpack::new_part(src, v2, Part::Data)
    }
    fn new_part(mut src: R, v2: &V2, part: Part) -> Result<Self, String> {
        let mut head = [0u8; 15];
        src.read_exact(&mut head)
            .map_err(|_| "That backup's data is damaged")?;
        if &head[..8] != MAGIC {
            return Err("That backup's data is damaged".into());
        }
        let mut prefix = [0u8; 7];
        prefix.copy_from_slice(&head[8..]);
        Ok(Unpack {
            src,
            cipher: v2.cipher(part)?,
            aad: format!("{}|{}", v2.aad, part.label()).into_bytes(),
            prefix,
            n: 0,
            buf: vec![],
            pos: 0,
            done: false,
        })
    }
    fn next_chunk(&mut self) -> Result<(), String> {
        let damaged = || "That backup's data is damaged or the code is wrong".to_owned();
        if self.done {
            return Err(damaged());
        }
        let mut len = [0u8; 4];
        self.src.read_exact(&mut len).map_err(|_| damaged())?;
        let len = u32::from_be_bytes(len) as usize;
        if !(16..=CHUNK + 16).contains(&len) {
            return Err(damaged());
        }
        let mut ct = vec![0u8; len];
        self.src.read_exact(&mut ct).map_err(|_| damaged())?;
        // Try as a middle chunk, then as the last one: the flag is in the nonce, so it can't be changed.
        let mid = chunk_nonce(&self.prefix, self.n, false);
        let plain = match self.cipher.decrypt(
            Nonce::from_slice(&mid),
            Payload {
                msg: &ct,
                aad: &self.aad,
            },
        ) {
            Ok(p) => p,
            Err(_) => {
                let last = chunk_nonce(&self.prefix, self.n, true);
                let p = self
                    .cipher
                    .decrypt(
                        Nonce::from_slice(&last),
                        Payload {
                            msg: &ct,
                            aad: &self.aad,
                        },
                    )
                    .map_err(|_| damaged())?;
                self.done = true;
                p
            }
        };
        self.n = self.n.checked_add(1).ok_or_else(damaged)?;
        self.buf = plain;
        self.pos = 0;
        Ok(())
    }
    fn take(&mut self, out: &mut [u8]) -> Result<(), String> {
        let mut got = 0;
        while got < out.len() {
            if self.pos == self.buf.len() {
                self.next_chunk()?;
                continue;
            }
            let n = (out.len() - got).min(self.buf.len() - self.pos);
            out[got..got + n].copy_from_slice(&self.buf[self.pos..self.pos + n]);
            self.pos += n;
            got += n;
        }
        Ok(())
    }
    /// After `E`: nothing may follow, and the last chunk must have been read.
    fn end(&mut self) -> Result<(), String> {
        let mut extra = [0u8; 1];
        if self.pos != self.buf.len()
            || !self.done
            || self.src.read(&mut extra).map_err(|e| e.to_string())? != 0
        {
            return Err("That backup's data is damaged".into());
        }
        Ok(())
    }
}

/// Unpack a v2 archive into `data` (db/) and `files` (files/), within the limits.
fn unpack(src: impl Read, v2: &V2, data: &Path, files: &Path, lim: &Limits) -> Result<(), String> {
    let mut u = Unpack::new(src, v2)?;
    mkdir_private(data)?;
    fs::create_dir_all(files).map_err(|e| e.to_string())?;
    let (mut entries, mut total) = (0u64, 0u64);
    loop {
        let mut kind = [0u8; 1];
        u.take(&mut kind)?;
        if kind[0] == b'E' {
            return u.end();
        }
        entries += 1;
        if entries > lim.entries {
            return Err("That backup holds more files than this app will restore".into());
        }
        let mut len = [0u8; 2];
        u.take(&mut len)?;
        let mut name = vec![0u8; usize::from(u16::from_be_bytes(len))];
        u.take(&mut name)?;
        let rel = String::from_utf8(name).map_err(|_| "That backup's data is damaged")?;
        let (top, rest) = safe_path(&rel, lim)?;
        let mut to = if top == "db" {
            data.to_owned()
        } else {
            files.to_owned()
        };
        for p in &rest {
            to.push(p);
        }
        match kind[0] {
            b'D' => {
                if top == "db" {
                    mkdir_private(&to)?
                } else {
                    fs::create_dir_all(&to).map_err(|e| e.to_string())?
                }
            }
            b'F' => {
                if rest.is_empty() {
                    return Err(format!(
                        "That backup holds a path this app won't write: {rel:?}"
                    ));
                }
                if let Some(parent) = to.parent() {
                    fs::create_dir_all(parent).map_err(|e| e.to_string())?;
                }
                let mut o = fs::OpenOptions::new();
                o.write(true).create_new(true);
                #[cfg(unix)]
                {
                    use std::os::unix::fs::OpenOptionsExt;
                    o.mode(if top == "db" { 0o600 } else { 0o644 });
                }
                let mut f =
                    std::io::BufWriter::new(o.open(&to).map_err(|e| format!("{rel}: {e}"))?);
                let mut size = 0u64;
                let mut piece = vec![0u8; CHUNK];
                loop {
                    let mut n = [0u8; 4];
                    u.take(&mut n)?;
                    let n = u32::from_be_bytes(n) as usize;
                    if n == 0 {
                        break;
                    }
                    if n > CHUNK {
                        return Err("That backup's data is damaged".into());
                    }
                    size += n as u64;
                    total += n as u64;
                    if size > lim.file || total > lim.total {
                        return Err(format!(
                            "That backup holds more data than this app will restore ({rel})"
                        ));
                    }
                    u.take(&mut piece[..n])?;
                    f.write_all(&piece[..n])
                        .map_err(|e| format!("{rel}: {e}"))?;
                }
                f.flush().map_err(|e| format!("{rel}: {e}"))?;
                // Synced with the whole staged copy before the swap (`durable::sync_tree`).
                crate::durable::point("after-write", &to.display())
                    .map_err(|e| format!("{rel}: {e}"))?;
            }
            _ => return Err("That backup's data is damaged".into()),
        }
    }
}

/// The secrets, sealed with the code (Node's seal: scrypt N=2^15 r=8 p=1, AES-256-GCM, base64 fields). The v1 format:
/// kept only so tests can make old backups to restore.
#[cfg(test)]
pub fn seal(obj: &Value, code: &str) -> Result<Value, String> {
    let (salt, iv) = (rand(16), rand(12));
    let k = key(code, &salt, 15, 8, 1)?;
    let mut out = Aes256Gcm::new_from_slice(&k)
        .map_err(|e| e.to_string())?
        .encrypt(
            Nonce::from_slice(&iv),
            Payload {
                msg: obj.to_string().as_bytes(),
                aad: b"",
            },
        )
        .map_err(|e| e.to_string())?;
    let tag = out.split_off(out.len() - 16);
    Ok(
        json!({ "v": 1, "kdf": "scrypt", "N": 1 << 15, "r": 8, "p": 1, "salt": B64.encode(salt), "iv": B64.encode(iv), "tag": B64.encode(tag), "data": B64.encode(out) }),
    )
}

pub fn unseal(sealed: &Value, code: &str) -> Result<Value, String> {
    let wrong = || "That backup code doesn't match this backup".to_owned();
    let b = |k: &str| {
        B64.decode(sealed[k].as_str().unwrap_or_default())
            .map_err(|_| wrong())
    };
    let n = sealed["N"].as_u64().unwrap_or(1 << 15);
    if !n.is_power_of_two() {
        return Err(wrong());
    }
    let k = key(
        code,
        &b("salt")?,
        n.trailing_zeros() as u8,
        sealed["r"].as_u64().unwrap_or(8) as u32,
        sealed["p"].as_u64().unwrap_or(1) as u32,
    )?;
    let mut msg = b("data")?;
    msg.extend(b("tag")?);
    let iv = b("iv")?;
    if iv.len() != 12 {
        return Err(wrong());
    }
    let plain = Aes256Gcm::new_from_slice(&k)
        .map_err(|e| e.to_string())?
        .decrypt(
            Nonce::from_slice(&iv),
            Payload {
                msg: &msg,
                aad: b"",
            },
        )
        .map_err(|_| wrong())?;
    serde_json::from_slice(&plain).map_err(|_| wrong())
}

// ---- Copying the database while it runs ----
// What pg_basebackup leaves out: directories kept empty, and files never copied.
const EMPTY_DIRS: [&str; 8] = [
    "pg_wal",
    "pg_stat_tmp",
    "pg_replslot",
    "pg_dynshmem",
    "pg_notify",
    "pg_serial",
    "pg_snapshots",
    "pg_subtrans",
];
const SKIP_FILES: [&str; 7] = [
    "postmaster.pid",
    "postmaster.opts",
    "backup_label",
    "tablespace_map",
    "pg_internal.init",
    "postgresql.auto.conf.tmp",
    "current_logfiles.tmp",
];

fn mkdir_private(p: &Path) -> Result<(), String> {
    fs::create_dir_all(p).map_err(|e| format!("{}: {e}", p.display()))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(p, fs::Permissions::from_mode(0o700));
    }
    Ok(())
}

/// The database folder into the archive under `rel` (pg_basebackup's rules: some folders kept empty, some files left
/// out). Links are never followed.
fn copy_tree(src: &Path, rel: &str, ar: &mut Archive, top: bool) -> Result<(), String> {
    ar.dir(rel)?;
    let entries = match fs::read_dir(src) {
        Ok(e) => e,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(e.to_string()),
    };
    for e in entries.flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        let (s, d) = (e.path(), format!("{rel}/{name}"));
        let Ok(ty) = e.file_type() else { continue };
        if ty.is_dir() {
            if top && EMPTY_DIRS.contains(&name.as_str()) {
                ar.dir(&d)?;
                if name == "pg_wal" {
                    ar.dir(&format!("{d}/archive_status"))?;
                }
                continue;
            }
            if name.starts_with("pgsql_tmp") {
                continue;
            }
            copy_tree(&s, &d, ar, false)?;
        } else if ty.is_file() {
            if SKIP_FILES.contains(&name.as_str()) || name.starts_with("pgsql_tmp") {
                continue;
            }
            ar.file(&d, &s)?; // a file dropped mid-copy is skipped
        }
    }
    Ok(())
}

/// The uploaded files folder into the archive (links are skipped, never followed).
fn pack_all(src: &Path, rel: &str, ar: &mut Archive) -> Result<(), String> {
    ar.dir(rel)?;
    let entries = match fs::read_dir(src) {
        Ok(e) => e,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(e.to_string()),
    };
    for e in entries.flatten() {
        let d = format!("{rel}/{}", e.file_name().to_string_lossy());
        match e.file_type() {
            Ok(t) if t.is_dir() => pack_all(&e.path(), &d, ar)?,
            Ok(t) if t.is_file() => {
                ar.file(&d, &e.path())?;
            }
            _ => {}
        }
    }
    Ok(())
}

/// A version 1 backup's plain folder back into place: no links, within the limits.
fn copy_all(
    src: &Path,
    dest: &Path,
    lim: &Limits,
    seen: &mut (u64, u64),
    depth: usize,
) -> Result<(), String> {
    if depth > lim.depth {
        return Err("That backup's folders are nested too deep".into());
    }
    fs::create_dir_all(dest).map_err(|e| e.to_string())?;
    for e in fs::read_dir(src).map_err(|e| e.to_string())?.flatten() {
        let (s, d) = (e.path(), dest.join(e.file_name()));
        let meta = fs::symlink_metadata(&s).map_err(|e| e.to_string())?;
        seen.0 += 1;
        if seen.0 > lim.entries {
            return Err("That backup holds more files than this app will restore".into());
        }
        if meta.file_type().is_symlink() {
            return Err(format!(
                "That backup holds a link this app won't follow: {}",
                s.display()
            ));
        } else if meta.is_dir() {
            copy_all(&s, &d, lim, seen, depth + 1)?;
        } else if meta.is_file() {
            seen.1 += meta.len();
            if meta.len() > lim.file || seen.1 > lim.total {
                return Err("That backup holds more data than this app will restore".into());
            }
            fs::copy(&s, &d).map_err(|e| format!("{}: {e}", s.display()))?;
        }
    }
    Ok(())
}

async fn copy_database(
    pg_port: u16,
    password: &str,
    data: &Path,
    ar: Archive,
) -> Result<Archive, String> {
    let url = format!(
        "postgres://postgres:{}@127.0.0.1:{pg_port}/postgres",
        crate::pg::enc(password)
    );
    // One connection: the backup and the temporary slot belong to this session.
    let mut c = sqlx::PgConnection::connect(&url)
        .await
        .map_err(|e| e.to_string())?;
    let slot = format!(
        "gtm_backup_{}_{}",
        std::process::id(),
        chrono::Utc::now().timestamp_millis()
    );
    let _ = sqlx::query("SELECT pg_create_physical_replication_slot($1, true, true)")
        .bind(&slot)
        .execute(&mut c)
        .await;
    sqlx::query("SELECT pg_backup_start($1, true)")
        .bind(format!(
            "GTM Engineers {}",
            chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true)
        ))
        .execute(&mut c)
        .await
        .map_err(|e| e.to_string())?;
    let d = data.to_owned();
    let copied = tokio::task::spawn_blocking(move || {
        let mut ar = ar;
        let r = copy_tree(&d, "db", &mut ar, true);
        r.map(|()| ar)
    })
    .await
    .map_err(|e| e.to_string());
    let stop: Result<(String, Option<String>), String> =
        sqlx::query_as("SELECT labelfile, spcmapfile FROM pg_backup_stop(false)")
            .fetch_one(&mut c)
            .await
            .map_err(|e| e.to_string());
    let mut ar = copied??;
    let (label, spcmap) = stop?;
    // The WAL from the backup's start to its end (and a little after), so the copy can be brought to a consistent state.
    let wal = data.join("pg_wal");
    for e in fs::read_dir(&wal).map_err(|e| e.to_string())?.flatten() {
        if !e.file_type().map(|t| t.is_file()).unwrap_or(false) {
            continue;
        }
        ar.file(
            &format!("db/pg_wal/{}", e.file_name().to_string_lossy()),
            &e.path(),
        )?;
    }
    ar.bytes("db/backup_label", label.as_bytes())?;
    if let Some(m) = spcmap.filter(|m| !m.is_empty()) {
        ar.bytes("db/tablespace_map", m.as_bytes())?;
    }
    let _ = c.close().await;
    Ok(ar)
}

/// A new empty file only this user can read (made that way, never loosened after).
fn new_private_file(p: &Path) -> Result<fs::File, String> {
    let _ = fs::remove_file(p);
    let mut o = fs::OpenOptions::new();
    o.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        o.mode(0o600);
    }
    o.open(p).map_err(|e| format!("{}: {e}", p.display()))
}

/// The portable copy (bundled pg_dump) sealed into `dump.enc` beside the data. Ok(false) when the tools aren't
/// bundled (a Windows build for now). The plain file lives only in the unfinished backup folder, this user only.
fn write_dump(work: &Path, db: &Db, v2: &V2) -> Result<bool, String> {
    let Some(pg_dir) = crate::pgtools::dir().filter(|d| crate::pgtools::present(d)) else {
        return Ok(false);
    };
    let plain = work.join(".dump.plain");
    drop(new_private_file(&plain)?);
    let r = (|| {
        crate::pgtools::dump(pg_dir, db.pg_port, &db.password, &plain)?;
        let mut ar = Archive::create_part(&work.join(DUMP_FILE), v2, Part::Dump)?;
        ar.file(DUMP_ENTRY, &plain)?;
        ar.finish()
    })();
    let _ = fs::remove_file(&plain);
    r.map(|()| true)
}

/// `dump.enc` opened into `out` (one file, checked chunk by chunk to its end).
fn extract_dump(dir: &Path, v2: &V2, out: &Path) -> Result<(), String> {
    let f = fs::File::open(dir.join(DUMP_FILE)).map_err(|e| e.to_string())?;
    let mut u = Unpack::new_part(std::io::BufReader::new(f), v2, Part::Dump)?;
    let damaged = || "That backup's portable copy is damaged".to_owned();
    let mut kind = [0u8; 1];
    u.take(&mut kind)?;
    let mut len = [0u8; 2];
    u.take(&mut len)?;
    let mut name = vec![0u8; usize::from(u16::from_be_bytes(len))];
    u.take(&mut name)?;
    if kind[0] != b'F' || name != DUMP_ENTRY.as_bytes() {
        return Err(damaged());
    }
    let mut o = std::io::BufWriter::new(new_private_file(out)?);
    let mut piece = vec![0u8; CHUNK];
    loop {
        let mut n = [0u8; 4];
        u.take(&mut n)?;
        let n = u32::from_be_bytes(n) as usize;
        if n == 0 {
            break;
        }
        if n > CHUNK {
            return Err(damaged());
        }
        u.take(&mut piece[..n])?;
        o.write_all(&piece[..n]).map_err(|e| e.to_string())?;
    }
    o.flush().map_err(|e| e.to_string())?;
    u.take(&mut kind)?;
    if kind[0] != b'E' {
        return Err(damaged());
    }
    u.end()
}

/// The portable copy opens with the code, and the bundled pg_restore reads it (when the tools are bundled).
fn check_dump(dir: &Path, v2: &V2) -> Result<(), String> {
    let tmp = dir.join(".dump-check");
    let r = extract_dump(dir, v2, &tmp).and_then(|()| {
        match crate::pgtools::dir().filter(|d| crate::pgtools::present(d)) {
            Some(pg) => crate::pgtools::check(pg, &tmp).map(|_| ()),
            None => Ok(()),
        }
    });
    let _ = fs::remove_file(&tmp);
    r.map_err(|e| format!("The portable copy didn't check out: {e}"))
}

#[cfg(test)]
pub(crate) static FORCE_DUMP: AtomicBool = AtomicBool::new(false);

/// Restore from the portable copy: the backup has one, the tools are bundled, and the bundled Postgres is another
/// major version than the backup's database copy.
fn from_dump(m: &Value) -> bool {
    if m["dump"] != DUMP_FILE {
        return false;
    }
    #[cfg(test)]
    if FORCE_DUMP.load(Ordering::SeqCst) {
        return true;
    }
    crate::pgtools::dir()
        .filter(|d| crate::pgtools::present(d))
        .and_then(crate::pgtools::server_major)
        .is_some_and(|v| Some(v.as_str()) != m["pg"].as_str())
}

/// A fresh database in `stage_db` (bundled initdb, the given password) with the portable copy loaded by the bundled
/// pg_restore; the temporary server is stopped before this returns.
fn load_dump(
    app_data: &Path,
    dir: &Path,
    v2: &V2,
    stage_db: &Path,
    password: &str,
) -> Result<(), String> {
    let pg_dir = crate::pgtools::dir()
        .filter(|d| crate::pgtools::present(d))
        .ok_or("This app has no pg_restore to load that backup")?
        .to_owned();
    let plain = app_data.join("restore.dump");
    let r = extract_dump(dir, v2, &plain).and_then(|()| {
        let (data, pw, file) = (stage_db.to_owned(), password.to_owned(), plain.clone());
        let logs = app_data.join("logs-restore");
        // Its own thread and runtime: a restore runs from sync code that may itself be inside a runtime.
        std::thread::spawn(move || {
            let rt = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .map_err(|e| e.to_string())?;
            rt.block_on(async move {
                let port = crate::pg::free_port(54420).ok_or("No free port for the restore")?;
                let mut pg = crate::pg::start(crate::pg::Start {
                    bin: pg_dir.clone(),
                    data,
                    port,
                    password: pw.clone(),
                    logs: logs.clone(),
                })
                .await
                .map_err(|e| format!("The restore's database didn't start: {e:?}"))?;
                let r = crate::pgtools::load(&pg_dir, port, &pw, &file);
                pg.stop();
                let _ = fs::remove_dir_all(&logs);
                r
            })
        })
        .join()
        .map_err(|_| "The restore stopped".to_owned())?
    });
    let _ = fs::remove_file(&plain);
    r
}

fn stamp(t: chrono::DateTime<chrono::Local>) -> String {
    t.format("%Y-%m-%d %H%M").to_string()
}

fn name_ok(n: &str) -> bool {
    let Some(rest) = n.strip_prefix(PREFIX) else {
        return false;
    };
    let (main, extra) = rest.split_at(rest.len().min(15));
    let b = main.as_bytes();
    main.len() == 15
        && b.iter().enumerate().all(|(i, c)| match i {
            4 | 7 => *c == b'-',
            10 => *c == b' ',
            _ => c.is_ascii_digit(),
        })
        && (extra.is_empty()
            || (extra.starts_with(" (")
                && extra.ends_with(')')
                && extra.len() > 3
                && extra[2..extra.len() - 1]
                    .bytes()
                    .all(|c| c.is_ascii_digit())))
}

fn size(p: &Path) -> u64 {
    match fs::metadata(p) {
        Ok(m) if m.is_dir() => fs::read_dir(p)
            .map(|r| r.flatten().map(|e| size(&e.path())).sum())
            .unwrap_or(0),
        Ok(m) => m.len(),
        Err(_) => 0,
    }
}

fn manifest(dir: &Path) -> Option<Value> {
    let m: Value =
        serde_json::from_str(&fs::read_to_string(dir.join("manifest.json")).ok()?).ok()?;
    (m["kind"] == KIND).then_some(m)
}

/// Backups the app made in this folder, newest first: (folder, made).
pub fn list(folder: &Path) -> Vec<(PathBuf, String)> {
    let Ok(rd) = fs::read_dir(folder) else {
        return vec![];
    };
    let mut v: Vec<(PathBuf, String)> = rd
        .flatten()
        .filter(|e| name_ok(&e.file_name().to_string_lossy()))
        .filter_map(|e| {
            manifest(&e.path())
                .map(|m| (e.path(), m["made"].as_str().unwrap_or_default().to_owned()))
        })
        .collect();
    v.sort_by(|a, b| b.1.cmp(&a.1));
    v
}

/// Keep 7 daily and 4 weekly backups the app made, under the size cap (`to_drop`); drop the rest and unfinished
/// copies left more than a day ago. Nothing else.
fn prune(folder: &Path) {
    for old in to_drop(&items(folder), CAP_BYTES) {
        let _ = fs::remove_dir_all(old);
    }
    let Ok(rd) = fs::read_dir(folder) else { return };
    for e in rd.flatten() {
        let n = e.file_name().to_string_lossy().into_owned();
        let Some(base) = n.strip_suffix(".partial") else {
            continue;
        };
        if !name_ok(base) {
            continue;
        }
        let old = e
            .metadata()
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| t.elapsed().ok())
            .is_some_and(|d| d.as_secs() > DAY_SECS as u64);
        if old {
            let _ = fs::remove_dir_all(e.path());
        }
    }
}

pub struct Db {
    pub pg_port: u16,
    pub password: String,
    pub data: PathBuf,
}

/// Write a backup into `folder` and test-open it (`verify`): (folder of the backup, made, bytes). Prunes the folder
/// (`prune`).
pub async fn backup_now(
    app_data: &Path,
    db: &Db,
    folder: &Path,
    secrets: &Value,
) -> Result<(PathBuf, String, u64), String> {
    backup_for(app_data, db, folder, secrets, Reason::Manual).await
}

pub async fn backup_for(
    app_data: &Path,
    db: &Db,
    folder: &Path,
    secrets: &Value,
    reason: Reason,
) -> Result<(PathBuf, String, u64), String> {
    if BUSY.swap(true, Ordering::SeqCst) {
        return Err("A backup is already running".into());
    }
    let out = async {
        fs::create_dir_all(folder).map_err(|e| format!("{}: {e}", folder.display()))?;
        let now = chrono::Local::now();
        let mut name = format!("{PREFIX}{}", stamp(now));
        let mut i = 2;
        while folder.join(&name).exists() {
            name = format!("{PREFIX}{} ({i})", stamp(now));
            i += 1;
        }
        let work = folder.join(format!("{name}.partial"));
        let dir = folder.join(&name);
        let _ = fs::remove_dir_all(&work);
        let res = async {
            mkdir_private(&work)?;
            let made = chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
            let pg = fs::read_to_string(db.data.join("PG_VERSION"))
                .map_err(|e| e.to_string())?
                .trim()
                .to_owned();
            // Version 2: the manifest first (the keys are tied to it), then everything encrypted.
            let mut m = new_manifest(&made, &pg, secrets);
            m["reason"] = json!(reason.as_str());
            let v2 = V2::new(&code(app_data)?, &m)?;
            let ar = Archive::create(&work.join("data.enc"), &v2)?;
            let mut ar = copy_database(db.pg_port, &db.password, &db.data, ar).await?;
            pack_all(&app_data.join("files"), "files", &mut ar)?;
            ar.finish()?;
            // The portable copy: a failure here keeps the backup (the database copy above is the one restored on
            // this version), and says so in the log.
            match write_dump(&work, db, &v2) {
                Ok(true) => m["dump"] = json!(DUMP_FILE),
                Ok(false) => {
                    eprintln!("gtm desktop: backup: no bundled pg_dump; database copy only")
                }
                Err(e) => {
                    let _ = fs::remove_file(work.join(DUMP_FILE));
                    eprintln!(
                        "gtm desktop: backup: the portable copy failed ({e}); database copy only"
                    );
                }
            }
            write_private(
                &work.join("secrets.enc"),
                v2.seal_secrets(secrets)?.to_string().as_bytes(),
            )?;
            write_private(
                &work.join("manifest.json"),
                serde_json::to_string_pretty(&m)
                    .unwrap_or_default()
                    .as_bytes(),
            )?;
            verify(app_data, &work).map_err(|e| format!("The new backup didn't check out: {e}"))?;
            fs::rename(&work, &dir).map_err(|e| e.to_string())?; // only a finished, checked backup carries the real name
            Ok::<String, String>(made)
        }
        .await;
        match res {
            Ok(made) => {
                prune(folder);
                let bytes = size(&dir);
                Ok((dir, made, bytes))
            }
            Err(e) => {
                let _ = fs::remove_dir_all(&work);
                Err(e)
            }
        }
    }
    .await;
    BUSY.store(false, Ordering::SeqCst);
    out
}

fn read_json(file: &Path) -> Result<Value, String> {
    // Small files only: a planted huge "secrets.enc" isn't read into memory.
    let meta = fs::metadata(file).map_err(|e| e.to_string())?;
    if meta.len() > 1 << 20 {
        return Err("That backup is damaged".into());
    }
    serde_json::from_str(&fs::read_to_string(file).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())
}

/// The backup's secrets, opened with the code (either version).
fn open_with(dir: &Path, m: &Value, code: &str) -> Result<Value, String> {
    let sealed = read_json(&dir.join("secrets.enc"))?;
    if m["version"] == 2 {
        V2::new(code, m)?.open_secrets(&sealed)
    } else {
        unseal(&sealed, code)
    }
}

/// The codes to try: the one typed, else this computer's own.
fn codes(app_data: &Path, typed: &str) -> Vec<String> {
    if !normal(typed).is_empty() {
        return vec![typed.to_owned()];
    }
    crate::keys::get(app_data, "backup_code")
        .and_then(|v| v.as_str().map(str::to_owned))
        .into_iter()
        .collect()
}

/// Fails when the code can't open this backup's secrets; changes nothing.
pub fn check_code(dir: &Path, code: &str) -> Result<(), String> {
    if normal(code).is_empty() {
        return Err("Enter the backup code".into());
    }
    let m = manifest(dir).ok_or("That folder isn't a GTM Engineers backup")?;
    open_with(dir, &m, code).map(|_| ())
}

pub struct Look {
    pub made: String,
    pub needs_code: bool,
}

/// Check a backup folder before anything changes.
pub fn inspect(app_data: &Path, secrets: Option<&Value>, dir: &Path) -> Result<Look, String> {
    let m = manifest(dir).ok_or("That folder isn't a GTM Engineers backup")?;
    let need: &[&str] = match m["version"].as_u64() {
        Some(2) => &["data.enc", "secrets.enc"],
        Some(1) | None => &["db/PG_VERSION", "db/backup_label", "files", "secrets.enc"],
        Some(_) => return Err("That backup was made by a newer version of the app".into()),
    };
    for f in need {
        if !dir.join(f).exists() {
            return Err("That backup is incomplete".into());
        }
    }
    let theirs = m["pg"].as_str().unwrap_or_default();
    if let Ok(here) = fs::read_to_string(app_data.join("postgres/PG_VERSION"))
        && here.trim() != theirs
        && !from_dump(&m)
    {
        return Err(format!(
            "That backup is from database version {theirs}; this app runs {}",
            here.trim()
        ));
    }
    let mine = secrets.map(fingerprint);
    Ok(Look {
        made: m["made"].as_str().unwrap_or_default().to_owned(),
        needs_code: mine.as_deref() != m["secrets"].as_str(),
    })
}

/// Is a postgres (ours, or one we can't rule out) running on this folder? Same check as the start's (`pg.rs`), on
/// every system.
fn postgres_running(data: &Path) -> bool {
    use crate::pg::{Leftover, judge, probe, read_pid_file};
    matches!(
        judge(data, read_pid_file(data).as_ref(), probe),
        Leftover::Ours(_) | Leftover::Unproven(_)
    )
}

/// Put a backup back, with the app's database stopped; then the app starts again. The code is needed when the
/// backup's secrets differ from this computer's (then they replace them, returned for the caller to save); on the same
/// computer this computer's own code is used. The data it replaces is kept once, as postgres.before-restore and
/// files.before-restore, until the next restore.
pub fn restore(
    app_data: &Path,
    secrets: Option<&Value>,
    dir: &Path,
    code: &str,
) -> Result<Option<Value>, String> {
    restore_with(app_data, secrets, dir, code, &Limits::default())
}

pub(crate) fn restore_with(
    app_data: &Path,
    secrets: Option<&Value>,
    dir: &Path,
    code: &str,
    lim: &Limits,
) -> Result<Option<Value>, String> {
    let look = inspect(app_data, secrets, dir)?;
    let m = manifest(dir).ok_or("That folder isn't a GTM Engineers backup")?;
    let v2 = m["version"] == 2;
    if look.needs_code && normal(code).is_empty() && (v2 || codes(app_data, "").is_empty()) {
        return Err("Enter the backup code".into());
    }
    // The code that opens it (and the secrets it holds). A version 1 backup on the same computer needs none.
    let mut opened: Option<(String, Value)> = None;
    if v2 || look.needs_code {
        let mut last = "Enter the backup code".to_owned();
        for c in codes(app_data, code) {
            match open_with(dir, &m, &c) {
                Ok(s) => {
                    opened = Some((c, s));
                    break;
                }
                Err(e) => last = e,
            }
        }
        let (_, s) = opened.as_ref().ok_or(last)?;
        if Some(fingerprint(s).as_str()) != m["secrets"].as_str() {
            return Err("That backup's secrets don't match its fingerprint".into());
        }
    }
    let data = app_data.join("postgres");
    if postgres_running(&data) {
        return Err("Stop the database before restoring".into());
    }
    // Crash-safe: everything goes into staging folders first, journaled; the live folders are only swapped once the
    // copy is complete and checked, and an interrupted swap is finished at the next start (`finish_interrupted`).
    let (stage_db, stage_files) = staging(app_data);
    let _ = fs::remove_dir_all(&stage_db);
    let _ = fs::remove_dir_all(&stage_files);
    journal(app_data, "unpacking")?;
    let res = (|| {
        crash_point("unpacking");
        if let (true, Some((c, s))) = (v2, opened.as_ref())
            && from_dump(&m)
        {
            // Another Postgres major version: the files come from data.enc, the database from the portable copy,
            // loaded into a fresh one with the backup's own database password.
            let keys = V2::new(c, &m)?;
            let skip = app_data.join("postgres.restoring-copy");
            let _ = fs::remove_dir_all(&skip);
            let f = fs::File::open(dir.join("data.enc")).map_err(|e| e.to_string())?;
            let r = unpack(std::io::BufReader::new(f), &keys, &skip, &stage_files, lim);
            let _ = fs::remove_dir_all(&skip);
            r?;
            let password = s["DB_PASSWORD"]
                .as_str()
                .filter(|p| !p.is_empty())
                .ok_or("That backup holds no database password")?;
            load_dump(app_data, dir, &keys, &stage_db, password)?;
        } else if let (true, Some((c, _))) = (v2, opened.as_ref()) {
            let keys = V2::new(c, &m)?;
            let f = fs::File::open(dir.join("data.enc")).map_err(|e| e.to_string())?;
            unpack(
                std::io::BufReader::new(f),
                &keys,
                &stage_db,
                &stage_files,
                lim,
            )?;
        } else {
            let mut seen = (0, 0);
            copy_all(&dir.join("db"), &stage_db, lim, &mut seen, 0)?;
            mkdir_private(&stage_db)?;
            copy_all(&dir.join("files"), &stage_files, lim, &mut seen, 0)?;
        }
        if !stage_db.join("PG_VERSION").exists() {
            return Err("That backup doesn't hold a database".to_owned());
        }
        fs::create_dir_all(&stage_files).map_err(|e| e.to_string())?;
        crate::restored::note(
            app_data,
            secrets,
            m["made"].as_str().unwrap_or_default(),
            &stage_db,
        )?;
        // Every restored file and folder on disk before the journal says "switching": after a power cut the swap is
        // finished from this copy, so it must be whole.
        crate::durable::sync_tree(&stage_db)
            .and_then(|()| crate::durable::sync_tree(&stage_files))
            .and_then(|()| crate::durable::sync_dir(app_data))
            .map_err(|e| format!("Couldn't save the restored copy to disk: {e}"))?;
        Ok::<(), String>(())
    })();
    if let Err(e) = res {
        // Nothing live was touched: the staging copy goes.
        let _ = fs::remove_dir_all(&stage_db);
        let _ = fs::remove_dir_all(&stage_files);
        let _ = fs::remove_file(app_data.join(JOURNAL));
        return Err(e);
    }
    crash_point("unpacked");
    // The backup's keys replace this computer's: the sealed keys are kept in the data folder first, so a crash after
    // the swap can still open them (with the pending request's code) and save them. Database, files and keys are one
    // step: the journal is only cleared once the keys are saved (`restore_keys_saved`).
    let theirs = if look.needs_code {
        opened.map(|(_, s)| s)
    } else {
        None
    };
    let with_keys = theirs.is_some();
    if with_keys {
        keep_keys(app_data, dir)?;
        crash_point("keys-kept");
    }
    journal_with(app_data, "switching", with_keys)?;
    crash_point("journaled");
    switch(app_data)?;
    crash_point("switched");
    if with_keys {
        journal_with(app_data, "keys", true)?;
        crash_point("keys-journaled");
    } else {
        // Done; a journal left by a failed removal only finds nothing left to swap at the next start.
        let _ = crate::durable::remove_file(&app_data.join(JOURNAL));
    }
    Ok(theirs)
}

/// Where a restore keeps the backup's sealed keys until they are saved.
const KEPT_KEYS: &str = "restore-keys";

/// Copy the backup's sealed keys (manifest and secrets.enc: still sealed with the backup code) into the data folder,
/// each written whole and synced, the folders too.
fn keep_keys(app_data: &Path, dir: &Path) -> Result<(), String> {
    let kept = app_data.join(KEPT_KEYS);
    let _ = fs::remove_dir_all(&kept);
    mkdir_private(&kept)?;
    for f in ["manifest.json", "secrets.enc"] {
        let bytes =
            fs::read(dir.join(f)).map_err(|e| format!("Couldn't start the restore: {e}"))?;
        crate::durable::write_atomic(&kept.join(f), &bytes)
            .map_err(|e| format!("Couldn't start the restore: {e}"))?;
    }
    crate::durable::sync_dir(app_data).map_err(|e| format!("Couldn't start the restore: {e}"))
}

/// Is a restore part way (its journal still on disk)?
pub fn restore_in_progress(app_data: &Path) -> bool {
    app_data.join(JOURNAL).exists()
}

/// A journaled restore past unpacking (switching live data, or saving its keys)?
pub fn switching(app_data: &Path) -> bool {
    fs::read_to_string(app_data.join(JOURNAL))
        .ok()
        .and_then(|t| serde_json::from_str::<Value>(&t).ok())
        .is_none_or(|j| j["step"] != "unpacking")
}

/// A restore whose database and files are in place but whose keys aren't saved yet?
pub fn keys_outstanding(app_data: &Path) -> bool {
    fs::read_to_string(app_data.join(JOURNAL))
        .ok()
        .and_then(|t| serde_json::from_str::<Value>(&t).ok())
        .is_some_and(|j| j["step"] == "keys")
}

/// The keys of a restore that is waiting to save them, opened with the pending request's code (or this computer's).
pub fn kept_keys(app_data: &Path, typed: &str) -> Result<Value, String> {
    let kept = app_data.join(KEPT_KEYS);
    let m = manifest(&kept).ok_or("The restored backup's keys are missing")?;
    let mut last = "Enter the backup code".to_owned();
    for c in codes(app_data, typed) {
        match open_with(&kept, &m, &c) {
            Ok(s) if Some(fingerprint(&s).as_str()) == m["secrets"].as_str() => return Ok(s),
            Ok(_) => last = "That backup's secrets don't match its fingerprint".into(),
            Err(e) => last = e,
        }
    }
    Err(last)
}

/// The restored keys are saved: the restore is over (journal and kept keys go, on disk before the caller removes the
/// pending request: a journal back from a power cut without its request and kept keys would be stuck).
pub fn restore_keys_saved(app_data: &Path) -> Result<(), String> {
    crate::durable::remove_file(&app_data.join(JOURNAL))
        .and_then(|()| crate::durable::remove_dir_all(&app_data.join(KEPT_KEYS)))
        .map_err(|e| format!("The backup was restored, but finishing it failed: {e}"))
}

#[cfg(test)]
thread_local! {
    /// Tests: the step of a restore at which the app "dies" (a panic: nothing after it runs, no cleanup).
    pub(crate) static CRASH_AT: std::cell::RefCell<Option<String>> = const { std::cell::RefCell::new(None) };
}

/// Tests: die here when this is the step asked for (a panic, or with a `durable` kill hook at "step", the process
/// ends). Does nothing in the app.
pub(crate) fn crash_point(_step: &str) {
    #[cfg(test)]
    let _ = crate::durable::point("step", &_step);
    #[cfg(test)]
    CRASH_AT.with(|c| {
        if c.borrow().as_deref() == Some(_step) {
            panic!("crashed at {_step}");
        }
    });
}

const JOURNAL: &str = "restore-journal.json";

fn staging(app_data: &Path) -> (PathBuf, PathBuf) {
    (
        app_data.join("postgres.restoring"),
        app_data.join("files.restoring"),
    )
}

/// Write the restore's step, synced to disk before the step starts.
fn journal(app_data: &Path, step: &str) -> Result<(), String> {
    journal_with(app_data, step, false)
}

/// `journal`, saying whether the restore replaces this computer's keys. Written to a new file and renamed over the
/// old one, so a crash leaves the old step or the new one, never half of either.
fn journal_with(app_data: &Path, step: &str, keys: bool) -> Result<(), String> {
    fs::create_dir_all(app_data).map_err(|e| e.to_string())?;
    let j = json!({ "step": step, "keys": keys }).to_string();
    crate::durable::write_atomic(&app_data.join(JOURNAL), j.as_bytes())
        .map_err(|e| format!("Couldn't save the restore's progress: {e}"))
}

/// Swap the staged copy in, each folder: the old .before-restore goes, live → .before-restore, staged → live. Safe to
/// run again after a crash at any point (a folder already swapped has no staged copy left). Each rename is on disk
/// (its folder synced) before the next step, and before the journal moves on.
fn switch(app_data: &Path) -> Result<(), String> {
    let (stage_db, stage_files) = staging(app_data);
    for (live, stage) in [
        (app_data.join("postgres"), stage_db),
        (app_data.join("files"), stage_files),
    ] {
        if !stage.exists() {
            continue;
        }
        let before = PathBuf::from(format!("{}.before-restore", live.display()));
        if live.exists() {
            let _ = fs::remove_dir_all(&before);
            crate::durable::rename(&live, &before).map_err(|e| e.to_string())?;
            crash_point("moved-aside");
        }
        crate::durable::rename(&stage, &live).map_err(|e| e.to_string())?;
        crash_point("one-swapped");
    }
    Ok(())
}

/// What `finish_interrupted` did with a restore the app was in the middle of.
#[derive(Debug, PartialEq)]
pub enum Recovery {
    /// No restore was part way.
    Clean,
    /// Dealt with (finished, or undone before anything live changed); what to log.
    Done(String),
    /// Database and files are in place; the keys are still to save (`keys_outstanding`).
    KeysNext(String),
}

/// At start, before the database: a restore the app was in the middle of when it stopped. Still copying: the copy
/// goes and the data is as it was. Swapping: the swap is finished (the copy was complete and checked). When the
/// restore brings its own keys, the journal stays at "keys" until the caller has saved them (`keys_outstanding`,
/// `kept_keys`, `restore_keys_saved`). Err: live data may be half switched and couldn't be finished; the journal
/// stays, and the app must not start on it: the caller keeps the request and its code.
pub fn finish_interrupted(app_data: &Path) -> Result<Recovery, String> {
    let Ok(text) = fs::read_to_string(app_data.join(JOURNAL)) else {
        return Ok(Recovery::Clean);
    };
    let j = serde_json::from_str::<Value>(&text).unwrap_or_default();
    let step = j["step"].as_str().unwrap_or("unpacking").to_owned();
    if step == "keys" {
        return Ok(Recovery::KeysNext(
            "A restore is waiting to save its keys".into(),
        ));
    }
    let (stage_db, stage_files) = staging(app_data);
    if step == "switching" {
        switch(app_data)
            .map_err(|e| format!("An interrupted restore couldn't be finished yet: {e}"))?;
        if j["keys"] == true {
            journal_with(app_data, "keys", true)
                .map_err(|e| format!("An interrupted restore couldn't be finished yet: {e}"))?;
            return Ok(Recovery::KeysNext(
                "An interrupted restore was finished; its keys are saved next".into(),
            ));
        }
        // Swapped: a journal that can't be removed only finds nothing left to swap next time.
        let _ = crate::durable::remove_file(&app_data.join(JOURNAL));
        return Ok(Recovery::Done("An interrupted restore was finished".into()));
    }
    // Nothing live changed: the copy goes. The journal is only removed once the copy is gone, so a failed clean-up is
    // tried again next start (and no new restore unpacks on top of it meanwhile: `restore_in_progress`).
    let cleaned = [&stage_db, &stage_files, &app_data.join(KEPT_KEYS)]
        .into_iter()
        .try_for_each(|d| crate::durable::remove_dir_all(d))
        .and_then(|()| crate::durable::remove_file(&app_data.join(JOURNAL)));
    Ok(Recovery::Done(match cleaned {
        Ok(()) => "A restore stopped before it changed anything; the data is as it was".into(),
        Err(e) => format!(
            "A restore stopped before it changed anything; the data is as it was (its copy couldn't be cleared yet: {e})"
        ),
    }))
}

pub fn due(cfg: &Value) -> bool {
    let b = &cfg["backup"];
    if b["auto"] == false {
        return false;
    }
    match b["last"]
        .as_str()
        .and_then(|l| chrono::DateTime::parse_from_rfc3339(l).ok())
    {
        Some(t) => chrono::Utc::now().signed_duration_since(t).num_seconds() >= DAY_SECS,
        None => true,
    }
}

/// The default folder: backups/ in the app's data folder (not Documents, which iCloud often syncs; a copy elsewhere
/// is the person's pick, or Export).
pub fn default_folder(app_data: &Path) -> PathBuf {
    app_data.join("backups")
}

/// The sync service a folder sits in (iCloud Drive, Dropbox, OneDrive, Google Drive, Box), if any: a live database
/// folder there gets copied half-written and can come back damaged.
pub fn synced(p: &Path) -> Option<&'static str> {
    let s = p.to_string_lossy().to_lowercase().replace('\\', "/");
    [
        ("/mobile documents/", "iCloud Drive"),
        ("com~apple~clouddocs", "iCloud Drive"),
        ("/icloud drive", "iCloud Drive"),
        ("/iclouddrive", "iCloud Drive"),
        ("/dropbox", "Dropbox"),
        ("/onedrive", "OneDrive"),
        ("/google drive", "Google Drive"),
        ("/googledrive", "Google Drive"),
        ("/library/cloudstorage/", "a cloud drive"),
        ("/box/", "Box"),
    ]
    .into_iter()
    .find(|(m, _)| s.contains(m))
    .map(|(_, n)| n)
}

/// Why a backup was made (kept in its manifest): the daily one, one asked for, one before an update changed the
/// database.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Reason {
    Daily,
    Manual,
    BeforeUpdate,
}

impl Reason {
    fn as_str(self) -> &'static str {
        match self {
            Reason::Daily => "daily",
            Reason::Manual => "manual",
            Reason::BeforeUpdate => "before-update",
        }
    }
}

/// One backup in the folder, for the list and for pruning.
#[derive(Clone, Debug)]
pub struct Item {
    pub dir: PathBuf,
    pub made: chrono::DateTime<chrono::Utc>,
    pub bytes: u64,
    pub reason: String,
}

/// Everything the app made in this folder, newest first, with sizes and reasons.
pub fn items(folder: &Path) -> Vec<Item> {
    list(folder)
        .into_iter()
        .filter_map(|(dir, made)| {
            let made = chrono::DateTime::parse_from_rfc3339(&made)
                .ok()?
                .with_timezone(&chrono::Utc);
            let reason = manifest(&dir)
                .and_then(|m| m["reason"].as_str().map(str::to_owned))
                .unwrap_or_else(|| "daily".into());
            Some(Item {
                bytes: size(&dir),
                dir,
                made,
                reason,
            })
        })
        .collect()
}

/// At most this much in backups: the oldest kept ones go first (never the newest, never the last one made before an
/// update).
pub const CAP_BYTES: u64 = 20 * 1024 * 1024 * 1024;
pub const KEEP_DAILY: usize = 7;
pub const KEEP_WEEKLY: usize = 4;

/// Which backups to delete: keep the newest of each of the last 7 days that have one, then the newest of each of the
/// 4 weeks before those, and the newest made before an update; then drop the oldest kept until under `cap`.
pub fn to_drop(items: &[Item], cap: u64) -> Vec<PathBuf> {
    use chrono::Datelike;
    let mut v: Vec<&Item> = items.iter().collect();
    v.sort_by_key(|i| std::cmp::Reverse(i.made));
    let mut keep: Vec<&Item> = vec![];
    let mut days: Vec<chrono::NaiveDate> = vec![];
    let mut weeks: Vec<(i32, u32)> = vec![];
    for it in &v {
        let local = it.made.with_timezone(&chrono::Local);
        let day = local.date_naive();
        if days.len() < KEEP_DAILY {
            if !days.contains(&day) {
                days.push(day);
                keep.push(it);
            }
            continue;
        }
        if days.contains(&day) {
            continue;
        }
        let w = local.iso_week();
        let week = (w.year(), w.week());
        if weeks.len() < KEEP_WEEKLY && !weeks.contains(&week) {
            weeks.push(week);
            keep.push(it);
        }
    }
    let protect: Vec<&Path> = v
        .first()
        .map(|n| n.dir.as_path())
        .into_iter()
        .chain(
            v.iter()
                .find(|i| i.reason == Reason::BeforeUpdate.as_str())
                .map(|i| i.dir.as_path()),
        )
        .collect();
    for p in &protect {
        if !keep.iter().any(|k| k.dir == *p)
            && let Some(it) = v.iter().find(|i| i.dir == *p)
        {
            keep.push(it);
        }
    }
    // The size cap: oldest first, never a protected one.
    keep.sort_by_key(|i| std::cmp::Reverse(i.made));
    let mut total: u64 = keep.iter().map(|k| k.bytes).sum();
    while total > cap {
        let Some(pos) = keep
            .iter()
            .rposition(|k| !protect.contains(&k.dir.as_path()))
        else {
            break;
        };
        total -= keep[pos].bytes;
        keep.remove(pos);
    }
    v.iter()
        .filter(|i| !keep.iter().any(|k| k.dir == i.dir))
        .map(|i| i.dir.clone())
        .collect()
}

/// Test-open a backup made on this computer: every chunk of data.enc decrypts in order up to its end mark, the
/// secrets open, and the database's own files (PG_VERSION, pg_control, backup_label) are in it. Changes nothing.
pub fn verify(app_data: &Path, dir: &Path) -> Result<(), String> {
    let m = manifest(dir).ok_or("That folder isn't a GTM Engineers backup")?;
    if m["version"] != 2 {
        return Ok(());
    }
    let mut last = "Enter the backup code".to_owned();
    for c in codes(app_data, "") {
        match open_with(dir, &m, &c) {
            Ok(_) => {
                let keys = V2::new(&c, &m)?;
                let f = fs::File::open(dir.join("data.enc")).map_err(|e| e.to_string())?;
                let names = walk(std::io::BufReader::new(f), &keys)?;
                for need in ["db/PG_VERSION", "db/global/pg_control", "db/backup_label"] {
                    if !names.iter().any(|n| n == need) {
                        return Err(format!("The backup is missing {need}"));
                    }
                }
                if m["dump"] == DUMP_FILE {
                    check_dump(dir, &keys)?;
                }
                return Ok(());
            }
            Err(e) => last = e,
        }
    }
    Err(last)
}

/// Read a v2 archive through to its end without writing anything: the names of the files in it.
fn walk(src: impl Read, v2: &V2) -> Result<Vec<String>, String> {
    let mut u = Unpack::new(src, v2)?;
    let mut names = vec![];
    let mut piece = vec![0u8; CHUNK];
    loop {
        let mut kind = [0u8; 1];
        u.take(&mut kind)?;
        if kind[0] == b'E' {
            u.end()?;
            return Ok(names);
        }
        let mut len = [0u8; 2];
        u.take(&mut len)?;
        let mut name = vec![0u8; usize::from(u16::from_be_bytes(len))];
        u.take(&mut name)?;
        let rel = String::from_utf8(name).map_err(|_| "That backup's data is damaged")?;
        match kind[0] {
            b'D' => {}
            b'F' => loop {
                let mut n = [0u8; 4];
                u.take(&mut n)?;
                let n = u32::from_be_bytes(n) as usize;
                if n == 0 {
                    break;
                }
                if n > CHUNK {
                    return Err("That backup's data is damaged".into());
                }
                u.take(&mut piece[..n])?;
            },
            _ => return Err("That backup's data is damaged".into()),
        }
        names.push(rel);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes_and_names() {
        let c = new_code();
        assert_eq!(c.len(), 34, "28 letters in groups of 4");
        assert_eq!(normal(&c).len(), CODE_LEN);
        assert!(
            c.split('-')
                .all(|g| g.len() == 4 && g.bytes().all(|b| ALPHABET.contains(&b)))
        );
        assert!(name_ok("GTM Engineers backup 2026-12-20 0630"));
        assert!(name_ok("GTM Engineers backup 2026-12-20 0630 (2)"));
        assert!(!name_ok("GTM Engineers backup 2026-12-20 0630.partial"));
        assert!(!name_ok("GTM Engineers backup 2026-12-2x 0630"));
    }

    #[test]
    fn seal_round_trip_and_wrong_code() {
        let s = json!({ "DB_PASSWORD": "pw", "ABM_SECRET_KEY": "k" });
        let b = seal(&s, "abcd-efgh-jkmn-pqrs-tuvw").expect("seal");
        assert_eq!(
            unseal(&b, "ABCDEFGHJKMNPQRSTUVW").expect("same code, any spacing"),
            s
        );
        assert!(unseal(&b, "AAAA-AAAA-AAAA-AAAA-AAAA").is_err());
    }

    /// Made by Node's backup.js `_seal` and `_fingerprint` (desktop/vectors/node-seal.json): Electron's backups open here.
    #[test]
    fn opens_node_backups() {
        let v: Value =
            serde_json::from_str(include_str!("../vectors/node-seal.json")).expect("vector");
        assert_eq!(
            unseal(&v["sealed"], v["code"].as_str().unwrap_or_default()).expect("unseal"),
            v["secrets"]
        );
        assert_eq!(
            fingerprint(&v["secrets"]),
            v["fingerprint"].as_str().unwrap_or_default()
        );
    }

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("gtm-bk2-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).expect("tmp");
        d
    }

    /// A v2 backup folder made the way backup_now makes one, from plain folders (no Postgres needed), plus anything
    /// `extra` writes into the archive (to plant bad entries).
    fn make_v2(
        out: &Path,
        code: &str,
        secrets: &Value,
        db: &Path,
        files: &Path,
        extra: impl FnOnce(&mut Archive),
    ) {
        fs::create_dir_all(out).expect("out");
        let m = new_manifest("2026-12-24T00:00:00.000Z", "17", secrets);
        let v2 = V2::new(code, &m).expect("keys");
        let mut ar = Archive::create(&out.join("data.enc"), &v2).expect("archive");
        copy_tree(db, "db", &mut ar, true).expect("db");
        pack_all(files, "files", &mut ar).expect("files");
        extra(&mut ar);
        ar.finish().expect("finish");
        write_private(
            &out.join("secrets.enc"),
            v2.seal_secrets(secrets)
                .expect("seal")
                .to_string()
                .as_bytes(),
        )
        .expect("secrets");
        write_private(&out.join("manifest.json"), m.to_string().as_bytes()).expect("manifest");
    }

    /// A fake app data folder: a "database" folder and an uploaded file, both big enough for several chunks.
    fn fake_app(root: &Path) -> (PathBuf, PathBuf) {
        let (db, files) = (root.join("src-db"), root.join("src-files"));
        fs::create_dir_all(db.join("base/1")).expect("db");
        fs::create_dir_all(db.join("pg_wal")).expect("wal");
        fs::write(db.join("PG_VERSION"), "17\n").expect("v");
        fs::write(db.join("postmaster.pid"), "1").expect("pid"); // left out
        let big: Vec<u8> = (0..300_000u32).map(|i| (i % 251) as u8).collect();
        fs::write(db.join("base/1/1259"), &big).expect("rel");
        fs::create_dir_all(files.join("uploads")).expect("files");
        fs::write(files.join("uploads/logo.txt"), "the logo").expect("logo");
        (db, files)
    }

    const CODE: &str = "ABCD-EFGH-JKMN-PQRS-TUVW-XYZ2-3456";

    #[test]
    fn v2_round_trip_everything_encrypted() {
        let root = tmp("rt");
        let (db, files) = fake_app(&root);
        let secrets = json!({ "DB_PASSWORD": "pw", "ABM_SECRET_KEY": "k" });
        let bk = root.join("GTM Engineers backup 2026-12-24 0000");
        make_v2(&bk, CODE, &secrets, &db, &files, |_| {});
        // Nothing readable in the folder: no db/ or files/, and the file's bytes aren't in the archive.
        assert!(!bk.join("db").exists() && !bk.join("files").exists());
        let enc = fs::read(bk.join("data.enc")).expect("enc");
        assert!(!enc.windows(8).any(|w| w == b"the logo"));
        // Another computer: restore with the code.
        let app = root.join("app");
        let other = json!({ "DB_PASSWORD": "other" });
        assert!(
            inspect(&app, Some(&other), &bk)
                .expect("inspect")
                .needs_code
        );
        let back = restore(&app, Some(&other), &bk, CODE).expect("restore");
        assert_eq!(back, Some(secrets));
        assert_eq!(
            fs::read(app.join("postgres/base/1/1259")).expect("rel"),
            fs::read(db.join("base/1/1259")).expect("src")
        );
        assert_eq!(
            fs::read_to_string(app.join("files/uploads/logo.txt")).expect("logo"),
            "the logo"
        );
        assert!(!app.join("postgres/postmaster.pid").exists());
        assert!(app.join("postgres/pg_wal/archive_status").is_dir());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn v2_wrong_code_and_tampering_change_nothing() {
        let root = tmp("bad");
        let (db, files) = fake_app(&root);
        let secrets = json!({ "DB_PASSWORD": "pw" });
        let bk = root.join("bk");
        make_v2(&bk, CODE, &secrets, &db, &files, |_| {});
        let app = root.join("app");
        fs::create_dir_all(app.join("files")).expect("app");
        fs::write(app.join("files/mine.txt"), "mine").expect("mine");
        let other = json!({ "DB_PASSWORD": "other" });
        let mine = || fs::read_to_string(app.join("files/mine.txt")).ok();
        // Wrong code.
        assert!(check_code(&bk, "AAAA-AAAA-AAAA-AAAA-AAAA-AAAA-AAAA").is_err());
        assert!(
            restore(
                &app,
                Some(&other),
                &bk,
                "AAAA-AAAA-AAAA-AAAA-AAAA-AAAA-AAAA"
            )
            .is_err()
        );
        assert_eq!(mine().as_deref(), Some("mine"));
        // One changed byte in the middle of the archive: refused, and what was there is back.
        let mut enc = fs::read(bk.join("data.enc")).expect("enc");
        let keep = enc.clone();
        let i = enc.len() / 2;
        enc[i] ^= 1;
        fs::write(bk.join("data.enc"), &enc).expect("tamper");
        assert!(restore(&app, Some(&other), &bk, CODE).is_err());
        assert_eq!(mine().as_deref(), Some("mine"));
        assert!(!app.join("postgres").exists(), "no half-restored database");
        // Cut off after the first chunk (no last chunk): refused.
        let first = 15 + 4 + u32::from_be_bytes(keep[15..19].try_into().expect("len")) as usize;
        fs::write(bk.join("data.enc"), &keep[..first]).expect("cut");
        assert!(restore(&app, Some(&other), &bk, CODE).is_err());
        assert_eq!(mine().as_deref(), Some("mine"));
        // A changed date in the manifest (the keys are tied to it): refused.
        fs::write(bk.join("data.enc"), &keep).expect("put back");
        let mut m: Value =
            serde_json::from_str(&fs::read_to_string(bk.join("manifest.json")).expect("m"))
                .expect("m");
        m["made"] = json!("2020-01-01T00:00:00.000Z");
        fs::write(bk.join("manifest.json"), m.to_string()).expect("m");
        assert!(check_code(&bk, CODE).is_err());
        // A planted manifest asking for huge scrypt settings: refused before any work.
        m["kdf"]["N"] = json!(1u64 << 30);
        fs::write(bk.join("manifest.json"), m.to_string()).expect("m");
        assert!(
            check_code(&bk, CODE)
                .expect_err("refused")
                .contains("key settings")
        );
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn v2_refuses_malicious_archives() {
        let root = tmp("evil");
        let (db, files) = fake_app(&root);
        let secrets = json!({ "DB_PASSWORD": "pw" });
        let other = json!({ "DB_PASSWORD": "other" });
        for (i, bad) in [
            "files/../../escaped.txt",
            "../escaped.txt",
            "/tmp/escaped.txt",
            "db/a/../../../escaped.txt",
            "elsewhere/x",
            "files/a\\..\\x",
            "files/C:x",
        ]
        .iter()
        .enumerate()
        {
            let bk = root.join(format!("bk{i}"));
            make_v2(&bk, CODE, &secrets, &db, &files, |ar| {
                ar.bytes(bad, b"pwned").expect("plant")
            });
            let app = root.join(format!("app{i}"));
            let e = restore(&app, Some(&other), &bk, CODE).expect_err("refused");
            assert!(e.contains("path"), "{bad}: {e}");
            assert!(!root.join("escaped.txt").exists() && !app.join("escaped.txt").exists());
            assert!(
                !app.join("postgres").exists() && !app.join("files").exists(),
                "nothing left behind"
            );
        }
        // A huge entry, and too many entries: refused at the limits.
        let bk = root.join("huge");
        make_v2(&bk, CODE, &secrets, &db, &files, |ar| {
            ar.bytes("files/huge.bin", &vec![7u8; 2_000_000])
                .expect("big")
        });
        let small = Limits {
            file: 1_000_000,
            ..Limits::default()
        };
        let e = restore_with(&root.join("app-huge"), Some(&other), &bk, CODE, &small)
            .expect_err("refused");
        assert!(e.contains("more data"), "{e}");
        let few = Limits {
            entries: 3,
            ..Limits::default()
        };
        let e = restore_with(&root.join("app-many"), Some(&other), &bk, CODE, &few)
            .expect_err("refused");
        assert!(e.contains("more files"), "{e}");
        let total = Limits {
            total: 100_000,
            ..Limits::default()
        };
        assert!(restore_with(&root.join("app-total"), Some(&other), &bk, CODE, &total).is_err());
        let _ = fs::remove_dir_all(&root);
    }

    /// A version 1 backup (plain db/ and files/, only the secrets sealed) still restores; links in it are refused.
    #[test]
    fn v1_backups_still_restore() {
        let root = tmp("v1");
        let (db, files) = fake_app(&root);
        let bk = root.join("bk");
        let mut seen = (0, 0);
        copy_all(&db, &bk.join("db"), &Limits::default(), &mut seen, 0).expect("db");
        fs::write(bk.join("db/backup_label"), "label").expect("label");
        copy_all(&files, &bk.join("files"), &Limits::default(), &mut seen, 0).expect("files");
        let secrets = json!({ "DB_PASSWORD": "pw" });
        let old = "ABCD-EFGH-JKMN-PQRS-TUVW";
        fs::write(
            bk.join("secrets.enc"),
            seal(&secrets, old).expect("seal").to_string(),
        )
        .expect("s");
        let m = json!({ "kind": KIND, "version": 1, "made": "2026-01-01T00:00:00.000Z", "pg": "17", "database": "pgdata", "secrets": fingerprint(&secrets) });
        fs::write(bk.join("manifest.json"), m.to_string()).expect("m");
        let app = root.join("app");
        let other = json!({ "DB_PASSWORD": "other" });
        assert!(restore(&app, Some(&other), &bk, "AAAA-AAAA-AAAA-AAAA-AAAA").is_err());
        assert_eq!(
            restore(&app, Some(&other), &bk, old).expect("restore"),
            Some(secrets.clone())
        );
        assert_eq!(
            fs::read_to_string(app.join("files/uploads/logo.txt")).expect("logo"),
            "the logo"
        );
        // Same computer: no code.
        let app2 = root.join("app2");
        assert_eq!(
            restore(&app2, Some(&secrets), &bk, "").expect("same computer"),
            None
        );
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink("/etc/hosts", bk.join("files/uploads/hosts")).expect("link");
            let e = restore(&root.join("app3"), Some(&secrets), &bk, "").expect_err("refused");
            assert!(e.contains("link"), "{e}");
            assert!(!root.join("app3/files").exists());
        }
        let _ = fs::remove_dir_all(&root);
    }

    /// A restore killed half way: while copying, the live data is untouched and the copy goes at the next start; while
    /// swapping, the next start finishes the swap.
    #[test]
    fn an_interrupted_restore_finishes_or_undoes() {
        let root = std::env::temp_dir().join(format!("gtm-restore-crash-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let live = |p: &str| root.join(p);
        let put = |p: &str, t: &str| {
            fs::create_dir_all(root.join(p)).expect("dir");
            fs::write(root.join(p).join("marker"), t).expect("write");
        };
        let read = |p: &str| fs::read_to_string(root.join(p).join("marker")).unwrap_or_default();
        // Killed while copying.
        put("postgres", "old db");
        put("files", "old files");
        put("postgres.restoring", "half");
        journal(&root, "unpacking").expect("journal");
        assert!(
            matches!(finish_interrupted(&root), Ok(Recovery::Done(n)) if n.contains("as it was"))
        );
        assert_eq!(read("postgres"), "old db");
        assert!(!live("postgres.restoring").exists() && !live(JOURNAL).exists());
        // Killed in the middle of the swap: postgres already swapped, files not yet.
        put("postgres.before-restore", "old db");
        put("postgres", "new db");
        put("files.restoring", "new files");
        journal(&root, "switching").expect("journal");
        assert!(
            matches!(finish_interrupted(&root), Ok(Recovery::Done(n)) if n.contains("finished"))
        );
        assert_eq!(read("postgres"), "new db");
        assert_eq!(read("files"), "new files");
        assert_eq!(read("files.before-restore"), "old files");
        assert_eq!(read("postgres.before-restore"), "old db");
        assert_eq!(finish_interrupted(&root), Ok(Recovery::Clean), "once");
        let _ = fs::remove_dir_all(&root);
    }

    const MINE: &str = r#"{"DB_PASSWORD":"mine"}"#;
    const THEIRS: &str = r#"{"DB_PASSWORD":"theirs","ABM_SECRET_KEY":"k"}"#;

    fn mine() -> Value {
        serde_json::from_str(MINE).expect("mine")
    }

    fn theirs() -> Value {
        serde_json::from_str(THEIRS).expect("theirs")
    }

    /// An app data folder (old database and files) with a pending restore of another computer's backup (its code in
    /// the request). (root, app)
    fn keyed_setup(name: &str) -> (PathBuf, PathBuf) {
        let root = tmp(name);
        let (db, files) = fake_app(&root);
        let bk = root.join("bk");
        make_v2(&bk, CODE, &theirs(), &db, &files, |_| {});
        let app = root.join("app");
        fs::create_dir_all(app.join("postgres")).expect("pg");
        fs::write(app.join("postgres/PG_VERSION"), "17\n").expect("v");
        fs::write(app.join("postgres/marker"), "old db").expect("old");
        fs::create_dir_all(app.join("files")).expect("files");
        fs::write(app.join("files/mine.txt"), "old").expect("mine");
        fs::write(
            app.join(crate::backups::PENDING),
            json!({ "dir": bk, "code": CODE }).to_string(),
        )
        .expect("pending");
        (root, app)
    }

    /// The backup's database (byte for byte), files and keys are all in place, and nothing of the restore is left.
    fn assert_restored(app: &Path, saved: Option<&Value>, step: &str) {
        assert_eq!(
            fs::read_to_string(app.join("files/uploads/logo.txt"))
                .ok()
                .as_deref(),
            Some("the logo"),
            "{step}: files"
        );
        let src = app.parent().expect("root").join("src-db/base/1/1259");
        assert!(
            fs::read(app.join("postgres/base/1/1259")).ok() == fs::read(src).ok(),
            "{step}: the database, whole"
        );
        assert!(
            !app.join("postgres/marker").exists() && !app.join("files/mine.txt").exists(),
            "{step}: the old database and files are aside"
        );
        assert_eq!(saved, Some(&theirs()), "{step}: keys");
        for left in [
            crate::backups::PENDING,
            JOURNAL,
            KEPT_KEYS,
            "postgres.restoring",
            "files.restoring",
        ] {
            assert!(!app.join(left).exists(), "{step}: {left} left over");
        }
    }

    /// Nothing changed: the old database and files are live, no restore under way.
    fn assert_untouched(app: &Path, step: &str) {
        assert_eq!(
            fs::read_to_string(app.join("postgres/marker"))
                .ok()
                .as_deref(),
            Some("old db"),
            "{step}: old database live"
        );
        assert!(
            app.join("files/mine.txt").exists(),
            "{step}: old files live"
        );
        assert!(!app.join(JOURNAL).exists(), "{step}: no journal");
    }

    /// The pending request, if there is one, is whole: it parses and still holds the code (or says it's done).
    fn assert_request_whole(app: &Path, step: &str) {
        let Ok(t) = fs::read_to_string(app.join(crate::backups::PENDING)) else {
            return;
        };
        let p: Value = serde_json::from_str(&t)
            .unwrap_or_else(|e| panic!("{step}: the request is damaged ({e}): {t:?}"));
        assert!(
            p["code"] == CODE || p["done"] == true,
            "{step}: the request lost its code: {t}"
        );
    }

    fn journal_step(app: &Path) -> Option<String> {
        let t = fs::read_to_string(app.join(JOURNAL)).ok()?;
        let j: Value = serde_json::from_str(&t).expect("the journal parses");
        j["step"].as_str().map(str::to_owned)
    }

    /// A restore from another computer's backup, killed at every step (and a keychain that refuses the keys): the
    /// next start always ends with the backup's database, files and keys together, and the request and the sealed
    /// keys are kept until the keys are saved for sure. (Before: the request was deleted first and the keys saved
    /// last, so a crash after the swap left a database without the keys that open it.)
    #[test]
    fn a_restore_killed_at_any_step_ends_with_database_files_and_keys_together() {
        use std::cell::RefCell;
        let mine = mine();
        let theirs = theirs();
        let setup = keyed_setup;
        let all_together = |app: &Path, saved: &RefCell<Option<Value>>, step: &str| {
            assert_restored(app, saved.borrow().as_ref(), step);
        };
        let steps = [
            "unpacking",
            "unpacked",
            "keys-kept",
            "journaled",
            "moved-aside",
            "one-swapped",
            "switched",
            "keys-journaled",
            "before-save",
            "saved",
            "marked",
            "cleaned",
        ];
        for step in steps {
            let (root, app) = setup(&format!("crash-{step}"));
            let saved: RefCell<Option<Value>> = RefCell::new(None);
            let save = |v: &Value| -> Result<(), String> {
                *saved.borrow_mut() = Some(v.clone());
                Ok(())
            };
            CRASH_AT.with(|c| *c.borrow_mut() = Some(step.to_owned()));
            let died = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                crate::backups::resume_restore(&app, &mine, &save)
            }));
            CRASH_AT.with(|c| *c.borrow_mut() = None);
            assert!(died.is_err(), "{step}: the crash point was reached");
            // The next start (with whatever keys are saved by now).
            let now = saved.borrow().clone().unwrap_or_else(|| mine.clone());
            let (keys, note) = crate::backups::resume_restore(&app, &now, &save)
                .unwrap_or_else(|e| panic!("{step}: {e}"));
            if !matches!(step, "marked" | "cleaned") {
                assert_eq!(keys.as_ref(), Some(&theirs), "{step}: {note:?}");
            }
            assert_eq!(note.as_deref(), Some("The backup was restored."), "{step}");
            all_together(&app, &saved, step);
            // And once more: nothing left to do.
            assert_eq!(
                crate::backups::resume_restore(&app, &theirs, &save).expect("again"),
                (None, None),
                "{step}"
            );
            let _ = fs::remove_dir_all(&root);
        }

        // The keychain refuses the keys: a clear stop (not a log line), the restore kept; the next try finishes it.
        let (root, app) = setup("keychain-says-no");
        let saved: RefCell<Option<Value>> = RefCell::new(None);
        let refuse =
            |_: &Value| -> Result<(), String> { Err("User interaction is not allowed".into()) };
        let e = crate::backups::resume_restore(&app, &mine, &refuse).expect_err("stops");
        assert!(e.contains("keys couldn't be saved"), "{e}");
        assert!(app.join(crate::backups::PENDING).exists() && keys_outstanding(&app));
        assert!(
            app.join("postgres/base/1/1259").exists(),
            "the data is back"
        );
        let e2 = crate::backups::resume_restore(&app, &mine, &refuse).expect_err("still stops");
        assert!(e2.contains("keys couldn't be saved"), "{e2}");
        let save = |v: &Value| -> Result<(), String> {
            *saved.borrow_mut() = Some(v.clone());
            Ok(())
        };
        let (keys, _) = crate::backups::resume_restore(&app, &mine, &save).expect("finished");
        assert_eq!(keys.as_ref(), Some(&theirs));
        all_together(&app, &saved, "keychain-says-no");
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn keeps_7_daily_4_weekly_under_the_cap() {
        let now = chrono::Utc::now();
        let gb = 1024 * 1024 * 1024u64;
        // Two a day for 60 days, 1 GB each, plus one made before an update 40 days ago.
        let mut all: Vec<Item> = (0..120)
            .map(|i| Item {
                dir: PathBuf::from(format!("b{i}")),
                made: now - chrono::Duration::hours(12 * i),
                bytes: gb,
                reason: "daily".into(),
            })
            .collect();
        all.push(Item {
            dir: PathBuf::from("update"),
            made: now - chrono::Duration::days(40),
            bytes: gb,
            reason: "before-update".into(),
        });
        let drop = to_drop(&all, CAP_BYTES);
        let kept: Vec<&Item> = all.iter().filter(|i| !drop.contains(&i.dir)).collect();
        assert_eq!(
            kept.len(),
            KEEP_DAILY + KEEP_WEEKLY + 1,
            "{:?}",
            kept.iter().map(|k| &k.dir).collect::<Vec<_>>()
        );
        assert!(
            kept.iter().any(|k| k.dir == Path::new("b0")),
            "the newest stays"
        );
        assert!(
            kept.iter().any(|k| k.dir == Path::new("update")),
            "the last before-update stays"
        );
        // Nothing older than ~5 weeks besides the before-update one.
        assert!(
            kept.iter()
                .filter(|k| k.reason == "daily")
                .all(|k| now - k.made < chrono::Duration::days(7 + 7 * 5))
        );
        // A tight cap: oldest kept go first, the protected two stay.
        let drop = to_drop(&all, 3 * gb);
        let kept: Vec<&Item> = all.iter().filter(|i| !drop.contains(&i.dir)).collect();
        assert_eq!(kept.len(), 3);
        assert!(
            kept.iter().any(|k| k.dir == Path::new("b0"))
                && kept.iter().any(|k| k.dir == Path::new("update"))
        );
        // Folders in sync services are recognised.
        assert_eq!(
            synced(Path::new(
                "/Users/a/Library/Mobile Documents/com~apple~CloudDocs/x"
            )),
            Some("iCloud Drive")
        );
        assert_eq!(
            synced(Path::new("C:\\Users\\a\\OneDrive\\GTM")),
            Some("OneDrive")
        );
        assert_eq!(
            synced(Path::new(
                "/Users/a/Library/Application Support/si.gtmengineers.desktop"
            )),
            None
        );
    }

    fn copy_dir(from: &Path, to: &Path) {
        fs::create_dir_all(to).expect("dir");
        for e in fs::read_dir(from).expect("read").flatten() {
            fs::copy(e.path(), to.join(e.file_name())).expect("copy");
        }
    }

    /// The portable copy: every backup holds one made by the bundled pg_dump (never the PATH's), test-read by the
    /// bundled pg_restore; a damaged one fails the check; and a restore onto another Postgres version (forced here)
    /// loads it into a fresh database: the rows and the files come back. Needs GTM_PG_DIR with pg_dump and pg_restore
    /// (desktop/build-pg-tools.sh).
    #[tokio::test]
    async fn portable_copy_back_up_lose_restore() {
        let Some(pg_dir) = crate::pg::test_pg_dir() else {
            eprintln!("skipped: set GTM_PG_DIR or PG_BIN");
            return;
        };
        if !crate::pgtools::present(&pg_dir) {
            eprintln!("skipped: no pg_dump / pg_restore in GTM_PG_DIR (desktop/build-pg-tools.sh)");
            return;
        }
        let _one = PG_TESTS.lock().await;
        crate::pgtools::set_dir(&pg_dir);
        let root = std::env::temp_dir().join(format!("gtm-backup-dump-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let user = root.join("user");
        fs::create_dir_all(user.join("files/uploads")).expect("files");
        fs::write(user.join("files/uploads/logo.txt"), "the logo").expect("logo");
        let pw = "pw-dump-1";
        let secrets = json!({ "DB_PASSWORD": pw, "ABM_SECRET_KEY": "abm-one" });
        let port = crate::pg::free_port(54402).expect("port");
        let start = |port: u16| {
            crate::pg::start(crate::pg::Start {
                bin: pg_dir.clone(),
                data: user.join("postgres"),
                port,
                password: pw.into(),
                logs: root.join("logs"),
            })
        };
        let rows = |port: u16| async move {
            let mut c = sqlx::PgConnection::connect(&crate::pg::url(port, pw))
                .await
                .expect("connect");
            let n: i64 = sqlx::query_scalar("select count(*) from notes where body like 'row %'")
                .fetch_one(&mut c)
                .await
                .unwrap_or(-1);
            n
        };
        let mut db = start(port).await.expect("start");
        {
            let mut c = sqlx::PgConnection::connect(&crate::pg::url(port, pw))
                .await
                .expect("connect");
            sqlx::raw_sql("create schema app; create table notes (id serial primary key, body text); insert into notes (body) select 'row ' || g from generate_series(1, 300) g; create table app.more (k text primary key); insert into app.more values ('a'), ('b')")
                .execute(&mut c)
                .await
                .expect("rows");
        }
        let info = Db {
            pg_port: port,
            password: pw.into(),
            data: user.join("postgres"),
        };
        let backups = root.join("backups");
        let (dir, _, _) = backup_now(&user, &info, &backups, &secrets)
            .await
            .expect("backup");
        let m = manifest(&dir).expect("manifest");
        assert_eq!(m["dump"], DUMP_FILE, "the backup holds the portable copy");
        assert!(dir.join(DUMP_FILE).exists());
        // Sealed: the plain copy never stays in the backup folder, and the sealed one doesn't read as a dump.
        assert!(!dir.join(".dump.plain").exists() && !dir.join(".dump-check").exists());
        let sealed = fs::read(dir.join(DUMP_FILE)).expect("read");
        assert!(!sealed.windows(5).any(|w| w == b"PGDMP"));
        verify(&user, &dir).expect("verified with pg_restore");
        {
            let bad = root.join("bad");
            copy_dir(&dir, &bad);
            let f = bad.join(DUMP_FILE);
            let mut b = fs::read(&f).expect("read");
            let mid = b.len() / 2;
            b[mid] ^= 0xff;
            fs::write(&f, b).expect("write");
            assert!(
                verify(&user, &bad).is_err(),
                "a damaged portable copy fails"
            );
        }
        // Lose them, then restore through the portable copy.
        {
            let mut c = sqlx::PgConnection::connect(&crate::pg::url(port, pw))
                .await
                .expect("connect");
            sqlx::raw_sql("delete from notes; drop schema app cascade")
                .execute(&mut c)
                .await
                .expect("delete");
        }
        fs::remove_file(user.join("files/uploads/logo.txt")).expect("rm");
        assert_eq!(rows(port).await, 0);
        db.stop();
        FORCE_DUMP.store(true, Ordering::SeqCst);
        let r = restore(&user, Some(&secrets), &dir, "");
        FORCE_DUMP.store(false, Ordering::SeqCst);
        assert!(r.expect("restore from the portable copy").is_none());
        assert!(
            !user.join("restore.dump").exists(),
            "the plain copy is gone"
        );
        let mut db = start(port).await.expect("start again");
        assert_eq!(rows(port).await, 300, "the rows are back");
        {
            let mut c = sqlx::PgConnection::connect(&crate::pg::url(port, pw))
                .await
                .expect("connect");
            let n: i64 = sqlx::query_scalar("select count(*) from app.more")
                .fetch_one(&mut c)
                .await
                .expect("schema back");
            assert_eq!(n, 2);
        }
        assert_eq!(
            fs::read_to_string(user.join("files/uploads/logo.txt")).expect("logo back"),
            "the logo"
        );
        db.stop();
        let _ = fs::remove_dir_all(&root);
    }

    /// Electron's backup.check.js: back up, lose the rows and the file, restore, see them back; then as another
    /// computer (other secrets): the code is needed, a wrong one changes nothing. Needs GTM_PG_DIR (a Postgres folder).
    #[tokio::test]
    async fn back_up_lose_restore() {
        let Some(pg_dir) = crate::pg::test_pg_dir() else {
            eprintln!("skipped: set GTM_PG_DIR or PG_BIN");
            return;
        };
        let _one = PG_TESTS.lock().await;
        let root = std::env::temp_dir().join(format!("gtm-backup-check-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let user = root.join("user");
        fs::create_dir_all(user.join("files/uploads")).expect("files");
        fs::write(user.join("files/uploads/logo.txt"), "the logo").expect("logo");
        let secrets = json!({ "DB_PASSWORD": "pw-check-1", "ABM_SECRET_KEY": "abm-one" });
        let port = crate::pg::free_port(54397).expect("port");
        let rows = |port: u16| async move {
            let url = crate::pg::url(port, "pw-check-1");
            let mut c = sqlx::PgConnection::connect(&url).await.expect("connect");
            let n: i64 = sqlx::query_scalar("select count(*) from notes")
                .fetch_one(&mut c)
                .await
                .unwrap_or(-1);
            n
        };
        let mut db = crate::pg::start(crate::pg::Start {
            bin: pg_dir.clone(),
            data: user.join("postgres"),
            port,
            password: "pw-check-1".into(),
            logs: root.join("logs"),
        })
        .await
        .expect("start");
        {
            let mut c = sqlx::PgConnection::connect(&crate::pg::url(port, "pw-check-1"))
                .await
                .expect("connect");
            sqlx::raw_sql("create table notes (id serial primary key, body text); insert into notes (body) select 'row ' || g from generate_series(1, 250) g")
                .execute(&mut c)
                .await
                .expect("rows");
        }
        let backups = root.join("backups");
        let info = Db {
            pg_port: port,
            password: "pw-check-1".into(),
            data: user.join("postgres"),
        };
        let (dir, made, bytes) = backup_now(&user, &info, &backups, &secrets)
            .await
            .expect("backup");
        assert!(
            bytes > 1_000_000 && !made.is_empty(),
            "a real copy: {bytes} bytes"
        );
        assert_eq!(list(&backups).len(), 1);
        // Test-opened: every chunk decrypts and the database's own files are in it.
        verify(&user, &dir).expect("verified");
        // A damaged copy fails the check.
        {
            let bad = root.join("bad");
            copy_dir(&dir, &bad);
            let f = bad.join("data.enc");
            let mut b = fs::read(&f).expect("read");
            let mid = b.len() / 2;
            b[mid] ^= 0xff;
            fs::write(&f, b).expect("write");
            assert!(verify(&user, &bad).is_err());
        }
        // Lose them.
        {
            let mut c = sqlx::PgConnection::connect(&crate::pg::url(port, "pw-check-1"))
                .await
                .expect("connect");
            sqlx::query("delete from notes")
                .execute(&mut c)
                .await
                .expect("delete");
        }
        fs::remove_file(user.join("files/uploads/logo.txt")).expect("rm");
        assert_eq!(rows(port).await, 0);
        assert!(
            restore(&user, Some(&secrets), &dir, "").is_err(),
            "refuses while the database runs"
        );
        db.stop();
        // Same computer: no code.
        assert!(
            restore(&user, Some(&secrets), &dir, "")
                .expect("restore")
                .is_none()
        );
        let mut db = crate::pg::start(crate::pg::Start {
            bin: pg_dir.clone(),
            data: user.join("postgres"),
            port,
            password: "pw-check-1".into(),
            logs: root.join("logs"),
        })
        .await
        .expect("start again");
        assert_eq!(rows(port).await, 250, "the rows are back");
        assert_eq!(
            fs::read_to_string(user.join("files/uploads/logo.txt")).expect("logo back"),
            "the logo"
        );
        assert!(
            user.join("postgres.before-restore").exists()
                && user.join("files.before-restore").exists()
        );
        db.stop();
        // Another computer (other secrets): the code is needed; a wrong one changes nothing.
        let other = json!({ "DB_PASSWORD": "other", "ABM_SECRET_KEY": "other" });
        let look = inspect(&user, Some(&other), &dir).expect("inspect");
        assert!(look.needs_code);
        assert!(restore(&user, Some(&other), &dir, "").is_err());
        assert!(restore(&user, Some(&other), &dir, "AAAA-AAAA-AAAA-AAAA-AAAA").is_err());
        let back =
            restore(&user, Some(&other), &dir, &code(&user).expect("code")).expect("with the code");
        assert_eq!(back, Some(secrets));
        let _ = fs::remove_dir_all(&root);
    }

    /// The restore keeps what went out since the backup (the database it replaces still
    /// says), inside the restored database, for the next start. Another computer's restore has none, and says so.
    /// Needs GTM_PG_DIR or PG_BIN.
    #[tokio::test]
    async fn a_restore_keeps_the_receipts_made_since_the_backup() {
        let Some(pg_dir) = crate::pg::test_pg_dir() else {
            eprintln!("skipped: set GTM_PG_DIR or PG_BIN");
            return;
        };
        let _one = PG_TESTS.lock().await;
        crate::pgtools::set_dir(&pg_dir);
        let root = std::env::temp_dir().join(format!("gtm-backup-receipts-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let user = root.join("user");
        fs::create_dir_all(user.join("files")).expect("files");
        let pw = "pw-receipts-1";
        let secrets = json!({ "DB_PASSWORD": pw, "ABM_SECRET_KEY": "abm-one" });
        let port = crate::pg::free_port(54397).expect("port");
        let mut db = crate::pg::start(crate::pg::Start {
            bin: pg_dir.clone(),
            data: user.join("postgres"),
            port,
            password: pw.into(),
            logs: root.join("logs"),
        })
        .await
        .expect("start");
        let sql = |q: &'static str| async move {
            let mut c = sqlx::PgConnection::connect(&crate::pg::url(port, pw))
                .await
                .expect("connect");
            sqlx::raw_sql(q).execute(&mut c).await.expect(q);
        };
        sql("create table social_publishes (company_id text, post_id text, status text, at timestamptz default now());
             insert into social_publishes values ('c', 'old', 'posted', now() - interval '3 days')").await;
        let info = Db {
            pg_port: port,
            password: pw.into(),
            data: user.join("postgres"),
        };
        let (dir, _, _) = backup_now(&user, &info, &root.join("backups"), &secrets)
            .await
            .expect("backup");
        sql("insert into social_publishes values ('c', 'went', 'posted')").await;
        db.stop();
        restore(&user, Some(&secrets), &dir, "").expect("restore");
        let note = |user: &Path| -> Value {
            let t = fs::read_to_string(user.join("postgres").join(crate::restored::NOTE))
                .expect("the note is in the restored database");
            serde_json::from_str(&t).expect("json")
        };
        let n = note(&user);
        let ids: Vec<&str> = n["receipts"]["rows"]["social_publishes"]
            .as_array()
            .expect("rows")
            .iter()
            .filter_map(|r| r["post_id"].as_str())
            .collect();
        assert_eq!(ids, ["went"], "{n}");
        assert!(n["made"].as_str().is_some_and(|m| m.len() > 10));
        // Another computer: nothing to read, the restore still goes through.
        let new_mac = root.join("new-mac");
        fs::create_dir_all(&new_mac).expect("dir");
        let other = json!({ "DB_PASSWORD": "other", "ABM_SECRET_KEY": "other" });
        restore(&new_mac, Some(&other), &dir, &code(&user).expect("code")).expect("restore");
        assert!(note(&new_mac)["receipts"].is_null());
        let _ = fs::remove_dir_all(&root);
    }

    // ---- Durability ----

    use crate::durable::hooks::{self, Act, Hook, KILLED};

    /// The order of every durable step of a whole restore (a power cut can't be made in a test, so the order is what
    /// is proven): every restored file and folder synced, then the journal says "switching"; each rename followed by
    /// its folder's sync before anything else; the journal moves to "keys" only after the swap is on disk; the
    /// request, journal and kept keys only ever written to a temp file and renamed over.
    #[test]
    fn a_restore_syncs_files_folders_and_each_rename_before_the_journal_moves_on() {
        let (root, app) = keyed_setup("order");
        let saved = std::cell::RefCell::new(None);
        let save = |v: &Value| -> Result<(), String> {
            *saved.borrow_mut() = Some(v.clone());
            Ok(())
        };
        hooks::trace_start();
        let res = crate::backups::resume_restore(&app, &mine(), &save);
        let t = hooks::trace_take();
        res.expect("restored");
        assert_restored(&app, saved.borrow().as_ref(), "order");
        let a = app.display().to_string();
        let t: Vec<String> = t.iter().map(|l| l.replace(&a, "@")).collect();
        let at = |line: &str| {
            t.iter()
                .position(|l| l == line)
                .unwrap_or_else(|| panic!("{line} missing from {t:#?}"))
        };
        let journal_renames: Vec<usize> = (0..t.len())
            .filter(|&i| t[i] == "rename @/restore-journal.json.tmp -> @/restore-journal.json")
            .collect();
        assert_eq!(
            journal_renames.len(),
            3,
            "unpacking, switching, keys: {t:#?}"
        );
        let switching = journal_renames[1];
        // Every restored file and folder is synced before the journal says "switching".
        let mut want = Vec::new();
        fn walk_all(d: &Path, rel: &str, out: &mut Vec<String>) {
            out.push(format!("sync-dir @/{rel}"));
            for e in fs::read_dir(d).expect("read").flatten() {
                let r = format!("{rel}/{}", e.file_name().to_string_lossy());
                if e.file_type().expect("type").is_dir() {
                    walk_all(&e.path(), &r, out);
                } else {
                    out.push(format!("sync-file @/{r}"));
                }
            }
        }
        walk_all(&app.join("postgres"), "postgres.restoring", &mut want);
        walk_all(&app.join("files"), "files.restoring", &mut want);
        assert!(want.len() > 6, "{want:?}");
        for w in &want {
            assert!(at(w) < switching, "{w} after the journal said switching");
        }
        let staged_root = at("sync-dir @/postgres.restoring");
        assert!(
            t[staged_root..switching].contains(&"sync-dir @".to_owned()),
            "the data folder synced after the staged copy, before switching"
        );
        // Each rename is followed at once by its folder's sync.
        let renames: Vec<usize> = (0..t.len())
            .filter(|&i| t[i].starts_with("rename "))
            .collect();
        for &i in &renames {
            let to = t[i].rsplit(" -> ").next().expect("to");
            let folder = to.rsplit_once('/').map_or("@", |(d, _)| d);
            assert_eq!(
                t.get(i + 1).map(String::as_str),
                Some(format!("sync-dir {folder}").as_str()),
                "after {}",
                t[i]
            );
        }
        // The swap, in order, between "switching" and "keys", each on disk before the next.
        let swap = [
            "rename @/postgres -> @/postgres.before-restore",
            "rename @/postgres.restoring -> @/postgres",
            "rename @/files -> @/files.before-restore",
            "rename @/files.restoring -> @/files",
        ]
        .map(at);
        assert!(switching < swap[0], "journal on disk before the first move");
        assert!(swap.windows(2).all(|w| w[0] + 1 < w[1]), "{swap:?}");
        assert!(
            swap[3] + 1 < journal_renames[2],
            "the swap is on disk before the journal says keys"
        );
        // Recovery material is never written in place.
        for name in [
            crate::backups::PENDING,
            JOURNAL,
            "restore-keys/secrets.enc",
            "restore-keys/manifest.json",
        ] {
            assert!(
                !t.contains(&format!("write @/{name}")),
                "{name} written in place"
            );
            assert!(
                t.iter().any(|l| l == &format!("write @/{name}.tmp")),
                "{name} written through a temp file: {t:#?}"
            );
        }
        for kept in ["restore-keys/secrets.enc", "restore-keys/manifest.json"] {
            assert!(at(&format!("rename @/{kept}.tmp -> @/{kept}")) < switching);
        }
        let _ = fs::remove_dir_all(&root);
    }

    /// A write that fails half way (disk full), a sync or a rename that fails, a folder sync that fails after a
    /// rename: the restore stops with an error, the request (with the code) and the journal stay whole and readable,
    /// and the next start finishes the restore (or, when it failed before anything live changed, nothing changed).
    #[test]
    fn a_restore_with_failing_writes_syncs_and_renames_never_loses_the_request_and_finishes_later()
    {
        use std::cell::RefCell;
        enum Then {
            /// Stopped part way: Err, journal at this step; the next start finishes.
            PartWay(&'static str),
            /// Nothing live changed; the person is told.
            Untouched(&'static str),
            /// Keys saved, the done mark failed: Err, the request still has its code; the next start finishes.
            Finishing,
        }
        let cases: [(&str, &str, usize, Act, Then); 9] = [
            (
                "write",
                "restore-pending.json",
                1,
                Act::Partial,
                Then::Untouched("couldn't be updated"),
            ),
            (
                "write",
                "restore-journal.json",
                2,
                Act::Partial,
                Then::PartWay("unpacking"),
            ),
            (
                "sync-file",
                "restore-journal.json",
                2,
                Act::Fail,
                Then::PartWay("unpacking"),
            ),
            (
                "write",
                "restore-keys/secrets.enc",
                1,
                Act::Partial,
                Then::PartWay("unpacking"),
            ),
            (
                "sync-file",
                "postgres.restoring/base",
                1,
                Act::Fail,
                Then::Untouched("Nothing was changed"),
            ),
            (
                "rename",
                "postgres.restoring",
                1,
                Act::Fail,
                Then::PartWay("switching"),
            ),
            (
                "after-rename",
                "postgres.restoring",
                1,
                Act::Fail,
                Then::PartWay("switching"),
            ),
            (
                "after-rename",
                "files.before-restore",
                1,
                Act::Fail,
                Then::PartWay("switching"),
            ),
            (
                "write",
                "restore-pending.json",
                2,
                Act::Partial,
                Then::Finishing,
            ),
        ];
        for (n, (at, subject, nth, act, then)) in cases.into_iter().enumerate() {
            let step = format!("{at} {subject} #{nth} {act:?}");
            let (root, app) = keyed_setup(&format!("fail-{n}"));
            let saved: RefCell<Option<Value>> = RefCell::new(None);
            let save = |v: &Value| -> Result<(), String> {
                *saved.borrow_mut() = Some(v.clone());
                Ok(())
            };
            hooks::set(Some(Hook::new(at, subject, nth, act)));
            let res = crate::backups::resume_restore(&app, &mine(), &save);
            assert!(hooks::fired(), "{step}: the failure was reached");
            hooks::set(None);
            assert_request_whole(&app, &step);
            match then {
                Then::PartWay(j) => {
                    let e = res.expect_err(&step);
                    assert!(e.contains("stopped part way"), "{step}: {e}");
                    assert_eq!(journal_step(&app).as_deref(), Some(j), "{step}: journal");
                    assert!(
                        app.join(crate::backups::PENDING).exists(),
                        "{step}: request kept"
                    );
                }
                Then::Untouched(said) => {
                    let (keys, note) = res.expect(&step);
                    assert!(
                        keys.is_none() && note.as_deref().is_some_and(|n| n.contains(said)),
                        "{step}: {note:?}"
                    );
                    assert_untouched(&app, &step);
                }
                Then::Finishing => {
                    let e = res.expect_err(&step);
                    assert!(e.contains("finishing it failed"), "{step}: {e}");
                    assert!(keys_outstanding(&app), "{step}: keys step kept");
                    let p: Value = serde_json::from_str(
                        &fs::read_to_string(app.join(crate::backups::PENDING)).expect("request"),
                    )
                    .expect("parses");
                    assert_eq!(p["code"], CODE, "{step}: the code is still there");
                }
            }
            // The next start.
            let now = saved.borrow().clone().unwrap_or_else(mine);
            let (_, note) = crate::backups::resume_restore(&app, &now, &save)
                .unwrap_or_else(|e| panic!("{step}: next start: {e}"));
            if let Then::Untouched(_) = then {
                if app.join(crate::backups::PENDING).exists() {
                    // The request was kept as it was (not updated): this start runs it.
                    assert_eq!(note.as_deref(), Some("The backup was restored."), "{step}");
                    assert_restored(&app, saved.borrow().as_ref(), &step);
                } else if note.is_none() {
                    assert_untouched(&app, &step);
                }
            } else {
                assert_eq!(note.as_deref(), Some("The backup was restored."), "{step}");
                assert_restored(&app, saved.borrow().as_ref(), &step);
            }
            let _ = fs::remove_dir_all(&root);
        }
    }

    /// The files can't be switched in (a lasting disk fault) after the database already was. Every
    /// following start fails recovery too: each one stops the app (Err), the request and its code stay whole, the
    /// journal stays at "switching", nothing is given up after 3 tries and no new unpack starts over the switch. Once
    /// the fault clears, the next start finishes the restore. The old code dropped the request on the 4th start and
    /// let the app open the restored database with the old files and keys.
    #[test]
    fn a_lasting_fault_during_recovery_never_drops_the_request_or_lets_the_app_start() {
        use std::cell::RefCell;
        let (root, app) = keyed_setup("lasting");
        let saved: RefCell<Option<Value>> = RefCell::new(None);
        let save = |v: &Value| -> Result<(), String> {
            *saved.borrow_mut() = Some(v.clone());
            Ok(())
        };
        hooks::set(Some(Hook::lasting(
            "rename",
            "files.restoring",
            1,
            Act::Fail,
        )));
        for start in 0..6 {
            let res = crate::backups::resume_restore(&app, &mine(), &save);
            let e = res.expect_err(&format!("start {start}: the app must not start"));
            assert!(e.contains("stopped part way"), "start {start}: {e}");
            assert_request_whole(&app, &format!("start {start}"));
            let p: Value = serde_json::from_str(
                &fs::read_to_string(app.join(crate::backups::PENDING)).expect("request kept"),
            )
            .expect("parses");
            assert_eq!(p["code"], CODE, "start {start}: the code is kept");
            assert_eq!(
                journal_step(&app).as_deref(),
                Some("switching"),
                "start {start}"
            );
            assert!(
                app.join("files.restoring").exists(),
                "start {start}: staged files kept"
            );
            assert!(
                saved.borrow().is_none(),
                "start {start}: keys not saved yet"
            );
        }
        assert!(hooks::fired());
        hooks::set(None);
        let (keys, note) =
            crate::backups::resume_restore(&app, &mine(), &save).expect("fault gone");
        assert_eq!(note.as_deref(), Some("The backup was restored."));
        assert_eq!(keys, Some(theirs()));
        assert_restored(&app, saved.borrow().as_ref(), "after the fault");
        let _ = fs::remove_dir_all(&root);
    }

    /// The child side of the process tests: does nothing unless a parent test runs it with GTM_RESTORE_CHILD (the app
    /// data folder) and GTM_RESTORE_KILL ("point|subject|nth"): it runs the restore and the hook ends the process
    /// there, as a crash would. Keys are "saved" to keychain.json beside the data folder.
    #[test]
    fn restore_child_process() {
        let (Ok(app), Ok(kill)) = (
            std::env::var("GTM_RESTORE_CHILD"),
            std::env::var("GTM_RESTORE_KILL"),
        ) else {
            return;
        };
        let app = PathBuf::from(app);
        let secrets: Value = std::env::var("GTM_RESTORE_SECRETS")
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_else(mine);
        let keychain = app.parent().expect("root").join("keychain.json");
        let save = |v: &Value| -> Result<(), String> {
            crate::durable::write_atomic(&keychain, v.to_string().as_bytes())
                .map_err(|e| e.to_string())
        };
        hooks::set(Some(Hook::kill_from(&kill).expect("kill spec")));
        let res = crate::backups::resume_restore(&app, &secrets, &save);
        panic!("not killed at {kill}: {res:?}");
    }

    /// Run the restore in a child process (this test binary, one test) that ends at `kill`. Asserts it ended there.
    fn run_child(app: &Path, kill: &str, secrets: Option<&Value>) {
        let mut c = std::process::Command::new(std::env::current_exe().expect("exe"));
        c.args([
            "--exact",
            "backup::tests::restore_child_process",
            "--nocapture",
            "--test-threads=1",
        ])
        .env("GTM_RESTORE_CHILD", app)
        .env("GTM_RESTORE_KILL", kill)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::piped());
        if let Some(s) = secrets {
            c.env("GTM_RESTORE_SECRETS", s.to_string());
        }
        let out = c.output().expect("child");
        assert_eq!(
            out.status.code(),
            Some(KILLED),
            "{kill}: the child wasn't killed there: {}",
            String::from_utf8_lossy(&out.stderr)
        );
    }

    /// A restore in another process, ended (no clean-up, no unwinding) at each disk step: after a file is written
    /// but not synced, half way through writing the request, journal or kept keys, after a rename but before its
    /// folder is synced, after the journal moves on, after a temp copy
    /// of the request is written but not renamed, and so on. The next start (this process) always ends with the
    /// backup's database (byte for byte), files and keys together; the request is never cut short.
    #[test]
    fn a_restore_killed_in_another_process_at_each_disk_step_ends_whole() {
        let kills = [
            "after-write|postgres.restoring/base/1/1259|1",
            "write|restore-pending.json|1|torn",
            "write|restore-journal.json|2|torn",
            "write|restore-keys/secrets.enc|1|torn",
            "write|restore-journal.json|3|torn",
            "write|restore-pending.json|2|torn",
            "after-sync-file|postgres.restoring/|1",
            "after-sync-dir|postgres.restoring|1",
            "after-sync-dir|files.restoring|1",
            "step|unpacked|1",
            "after-write|restore-keys/secrets.enc|1",
            "after-rename|restore-keys/secrets.enc|1",
            "after-write|restore-journal.json|2",
            "after-sync-file|restore-journal.json|2",
            "after-rename|restore-journal.json|2",
            "after-rename|postgres.before-restore|1",
            "after-rename|postgres.restoring|1",
            "after-rename-sync|postgres.restoring|1",
            "after-rename|files.restoring|1",
            "after-rename|restore-journal.json|3",
            "after-write|restore-pending.json|1",
            "after-rename|restore-pending.json|1",
            "step|saved|1",
            "after-write|restore-pending.json|2",
            "after-rename|restore-pending.json|2",
            "step|cleaned|1",
        ];
        for (i, kill) in kills.iter().enumerate() {
            let (root, app) = keyed_setup(&format!("proc-{i}"));
            run_child(&app, kill, None);
            assert_request_whole(&app, kill);
            let _ = journal_step(&app);
            let keychain = root.join("keychain.json");
            let read_keys = || {
                fs::read_to_string(&keychain)
                    .ok()
                    .map(|t| serde_json::from_str::<Value>(&t).expect("keychain whole"))
            };
            let save = |v: &Value| -> Result<(), String> {
                crate::durable::write_atomic(&keychain, v.to_string().as_bytes())
                    .map_err(|e| e.to_string())
            };
            let now = read_keys().unwrap_or_else(mine);
            let (_, note) = crate::backups::resume_restore(&app, &now, &save)
                .unwrap_or_else(|e| panic!("{kill}: next start: {e}"));
            assert_eq!(note.as_deref(), Some("The backup was restored."), "{kill}");
            assert_restored(&app, read_keys().as_ref(), kill);
            let _ = fs::remove_dir_all(&root);
        }
    }

    /// One real-Postgres backup test of this file at a time (a backup is one at a time in the app, `BUSY`).
    static PG_TESTS: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

    fn copy_tree_plain(from: &Path, to: &Path) {
        fs::create_dir_all(to).expect("dir");
        for e in fs::read_dir(from).expect("read").flatten() {
            if e.file_type().expect("type").is_dir() {
                copy_tree_plain(&e.path(), &to.join(e.file_name()));
            } else {
                fs::copy(e.path(), to.join(e.file_name())).expect("copy");
            }
        }
    }

    /// On a real Postgres: a known row, backed up, then changed; the restore runs in another process and is ended
    /// part way (while the staged copy is being synced, and after the database folder is swapped but before the
    /// files folder is); the next start finishes it, and Postgres started on the restored folder has the known row
    /// back. Needs GTM_PG_DIR or PG_BIN.
    #[tokio::test]
    async fn a_real_database_restore_killed_part_way_comes_back_whole() {
        let Some(pg_dir) = crate::pg::test_pg_dir() else {
            eprintln!("skipped: set GTM_PG_DIR or PG_BIN");
            return;
        };
        let _one = PG_TESTS.lock().await;
        let root = tmp("real-pg-kill");
        let user = root.join("user");
        fs::create_dir_all(user.join("files/uploads")).expect("files");
        fs::write(user.join("files/uploads/logo.txt"), "the logo").expect("logo");
        let pw = "pw-kill-1";
        let secrets = json!({ "DB_PASSWORD": pw, "ABM_SECRET_KEY": "abm-kill" });
        let port = crate::pg::free_port(54460).expect("port");
        let start = || {
            crate::pg::start(crate::pg::Start {
                bin: pg_dir.clone(),
                data: user.join("postgres"),
                port,
                password: pw.into(),
                logs: root.join("logs"),
            })
        };
        let body = |port: u16| async move {
            let mut c = sqlx::PgConnection::connect(&crate::pg::url(port, pw))
                .await
                .expect("connect");
            sqlx::query_scalar::<_, String>("select body from known where id = 1")
                .fetch_one(&mut c)
                .await
                .expect("row")
        };
        let mut db = start().await.expect("start");
        {
            let mut c = sqlx::PgConnection::connect(&crate::pg::url(port, pw))
                .await
                .expect("connect");
            sqlx::raw_sql("create table known (id int primary key, body text); insert into known values (1, 'the known row')")
                .execute(&mut c)
                .await
                .expect("row");
        }
        let info = Db {
            pg_port: port,
            password: pw.into(),
            data: user.join("postgres"),
        };
        // Other files' tests (upgrade.rs) back up too, one at a time.
        let dir = loop {
            match backup_now(&user, &info, &root.join("backups"), &secrets).await {
                Ok((dir, _, _)) => break dir,
                Err(e) if e.contains("already running") => {
                    tokio::time::sleep(std::time::Duration::from_millis(200)).await
                }
                Err(e) => panic!("backup: {e}"),
            }
        };
        {
            let mut c = sqlx::PgConnection::connect(&crate::pg::url(port, pw))
                .await
                .expect("connect");
            sqlx::query("update known set body = 'changed' where id = 1")
                .execute(&mut c)
                .await
                .expect("change");
        }
        fs::write(user.join("files/uploads/logo.txt"), "changed").expect("change file");
        db.stop();
        let changed_db = root.join("changed-db");
        copy_tree_plain(&user.join("postgres"), &changed_db);
        for kill in [
            "after-sync-file|postgres.restoring/base|10",
            "after-rename-sync|postgres.restoring|1",
        ] {
            for p in [
                "postgres",
                "postgres.before-restore",
                "files.before-restore",
            ] {
                let _ = fs::remove_dir_all(user.join(p));
            }
            copy_tree_plain(&changed_db, &user.join("postgres"));
            fs::write(user.join("files/uploads/logo.txt"), "changed").expect("change file");
            crate::backups::write_pending(&user, &json!({ "dir": dir, "code": "" }))
                .expect("pending");
            run_child(&user, kill, Some(&secrets));
            let save =
                |_: &Value| -> Result<(), String> { panic!("same computer: no keys to save") };
            let (keys, note) = crate::backups::resume_restore(&user, &secrets, &save)
                .unwrap_or_else(|e| panic!("{kill}: next start: {e}"));
            assert!(keys.is_none(), "{kill}");
            assert_eq!(note.as_deref(), Some("The backup was restored."), "{kill}");
            assert!(!user.join(crate::backups::PENDING).exists() && !user.join(JOURNAL).exists());
            let mut db = start()
                .await
                .unwrap_or_else(|e| panic!("{kill}: start on the restored folder: {e:?}"));
            assert_eq!(body(port).await, "the known row", "{kill}");
            db.stop();
            assert_eq!(
                fs::read_to_string(user.join("files/uploads/logo.txt")).expect("logo"),
                "the logo",
                "{kill}"
            );
        }
        let _ = fs::remove_dir_all(&root);
    }
}
