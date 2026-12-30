mod relations;
mod align28;
mod predict28;
mod student41;
mod router41;
mod calibration25;
mod bilingual;
mod eco;
mod decode;
mod graph35;
mod graph39;
mod panel39;
mod lexicon39;
mod head35;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    ffi::{c_char, c_int, c_void, CString},
    fs::File,
    io::{self, BufRead, Read, Write},
    path::{Path},
    ptr::NonNull,
};
use tokenizers::Tokenizer;
use unicode_normalization::UnicodeNormalization;

const LIMIT: usize = 16384;
type Result<T> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;
unsafe extern "C" {
    fn nx_open(model: *const c_char, threads: c_int) -> *mut c_void;
    fn nx_close(s: *mut c_void);
}
struct Session(NonNull<c_void>, #[allow(dead_code)] Option<Vec<u64>>);
impl Session {
    fn new(model: &Path, threads: i32) -> Result<Self> {
        let p = CString::new(model.to_str().ok_or("model path")?)?;
        let ptr = unsafe { nx_open(p.as_ptr(), threads) };
        Ok(Self(NonNull::new(ptr).ok_or("ORT session failed")?,None))
    }

}
impl Drop for Session {
    fn drop(&mut self) {
        unsafe { nx_close(self.0.as_ptr()) }
    }
}
fn check_sha(path: &Path, expected: &str) -> Result<()> {
    let mut file = File::open(path)?;
    let mut sha = Sha256::new();
    // A single bounded buffer reduces read calls on the large immutable graphs.
    let mut chunk = vec![0u8; 256 * 1024];
    loop {
        match file.read(&mut chunk) {
            Ok(0) => break,
            Ok(n) => sha.update(&chunk[..n]),
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(e.into()),
        }
    }
    if format!("{:x}", sha.finalize()) != expected {
        return Err(format!("SHA mismatch: {}", path.display()).into());
    }
    Ok(())
}
