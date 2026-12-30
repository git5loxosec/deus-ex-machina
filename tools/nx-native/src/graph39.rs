//! Construct a pinned ORT FlatBuffer without writing a second set of models.
//! Only the recipe is compiled in. Large weights come from the same stream
//! as the full SHA-256 check, including bytes omitted from the optimized graph.
use super::*;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
pub static BUILT: AtomicU64 = AtomicU64::new(0);
pub static FALLBACK: AtomicU64 = AtomicU64::new(0);
pub static MAP_US: AtomicU64 = AtomicU64::new(0);
pub static ORT_US: AtomicU64 = AtomicU64::new(0);
pub const DEC: &str = "decoder_model_merged_quantized.onnx";
unsafe extern "C" {
    fn nx_open_ort39(data: *const u8, len: usize, decoder: c_int) -> *mut c_void;
}
fn plan(name: &str) -> Option<&'static [u8]> {
    match name {
        "pair-int8.onnx" => Some(include_bytes!("../graphs39/pair-int8.plan")),
        "beto-v22-int8.onnx" => Some(include_bytes!("../graphs39/beto-v22-int8.plan")),
        "albert-v22-int8.onnx" => Some(include_bytes!("../graphs39/albert-v22-int8.plan")),
        "e5-model_quantized.onnx" => Some(include_bytes!("../graphs39/e5-model_quantized.plan")),
        "encoder_model_quantized.onnx" => {
            Some(include_bytes!("../graphs39/encoder_model_quantized.plan"))
        }
        DEC => Some(include_bytes!(
            "../graphs39/decoder_model_merged_quantized.plan"
        )),
        _ => None,
    }
}
pub fn enabled(name: &str) -> bool {
    plan(name).is_some() && std::env::var_os("DEM_NX_V39_ONNX").is_none_or(|x| x != "1")
}
struct Header<'a>(&'a [u8]);
impl<'a> Header<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8]> {
        let (data, rest) = self.0.split_at_checked(n).ok_or("short plan")?;
        self.0 = rest;
        Ok(data)
    }
    fn int(&mut self) -> Result<usize> {
        Ok(u32::from_le_bytes(self.take(4)?.try_into()?) as usize)
    }
}
fn range(dst: &mut [u8], pos: usize, n: usize) -> Result<&mut [u8]> {
    dst.get_mut(pos..pos.checked_add(n).ok_or("graph size")?)
        .ok_or_else(|| "graph offset".into())
}
struct Graph {
    storage: Vec<u64>,
    len: usize,
}
impl Graph {
    fn read(
        mut input: impl Read,
        recipe: &[u8],
        expected: &str,
        verify_graph: bool,
    ) -> Result<Self> {
        let mut p = Header(recipe);
        if p.take(4)? != b"NX39" {
            return Err("graph header".into());
        }
        let n = p.int()?;
        let len = p.int()?;
        let digest = p.take(32)?;
        if !(8..=192 * 1024 * 1024).contains(&len) || n == 0 || n > 192 * 1024 * 1024 {
            return Err("graph size".into());
        }
        // Request zeroed pages directly. No separate userspace fill before
        // writing the pinned graph. Keep allocation failure recoverable.
        let words = len.div_ceil(8);
        let layout = std::alloc::Layout::array::<u64>(words)?;
        // SAFETY: length is checked above, layout is nonzero. Vec takes sole
        // ownership with identical global allocator, capacity and alignment.
        // All zero bytes form valid u64s, including any trailing padding.
        let mut storage = unsafe {
            let ptr = std::alloc::alloc_zeroed(layout).cast::<u64>();
            if ptr.is_null() {
                return Err("model allocation failed".into());
            }
            Vec::from_raw_parts(ptr, words, words)
        };
        // SAFETY: all u64 bit patterns are valid. The initialized allocation
        // contains at least len bytes. No other access while borrowed.
        let out = unsafe { std::slice::from_raw_parts_mut(storage.as_mut_ptr().cast::<u8>(), len) };
        let mut h = Sha256::new();
        let mut tmp = vec![0u8; 65536];
        let mut cursor = 0;
        let count = p.int()?;
        for i in 0..=count {
            let (pos, dest, size) = if i == count {
                (n, 0, 0)
            } else {
                (p.int()?, p.int()?, p.int()?)
            };
            if pos < cursor || pos > n || size > n - pos {
                return Err("invalid graph record".into());
            }
            while cursor < pos {
                let m = (pos - cursor).min(tmp.len());
                input.read_exact(&mut tmp[..m])?;
                h.update(&tmp[..m]);
                cursor += m;
            }
            for chunk in range(out, dest, size)?.chunks_mut(256 * 1024) {
                input.read_exact(chunk)?;
                h.update(&*chunk);
            }
            cursor = pos + size;
        }
        if input.read(&mut [0u8; 1])? != 0 || format!("{:x}", h.finalize()) != expected {
            return Err("model SHA mismatch".into());
        }
        for _ in 0..p.int()? {
            let (pos, size) = (p.int()?, p.int()?);
            range(out, pos, size)?.copy_from_slice(p.take(size)?);
        }
        if !p.0.is_empty()
            || &out[4..8] != b"ORTM"
            || (verify_graph && &Sha256::digest(&*out)[..] != digest)
        {
            return Err("ORT recipe mismatch".into());
        }
        Ok(Self { storage, len })
    }
}
pub fn open(input: impl Read, name: &str, sha: &str) -> Result<Option<Session>> {
    let strict = cfg!(debug_assertions) || std::env::var_os("DEM_NX_VERIFY_GRAPH").is_some();
    let graph = eco::watch(&MAP_US, || {
        Graph::read(input, plan(name).ok_or("unknown plan")?, sha, strict)
    })?;
    // SAFETY: immutable, aligned bytes stay owned by Session. Drop releases
    // the CPU ORT handle before the backing allocation and after scoped runs.
    let raw = eco::watch(&ORT_US, || unsafe {
        nx_open_ort39(
            graph.storage.as_ptr().cast(),
            graph.len,
            i32::from(name == DEC),
        )
    });
    if let Some(ptr) = NonNull::new(raw) {
        BUILT.fetch_add(1, Relaxed);
        return Ok(Some(Session(ptr, Some(graph.storage))));
    }
    FALLBACK.fetch_add(1, Relaxed);
    Ok(None)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn malformed_recipes_never_reach_runtime() {
        for recipe in [&b""[..], b"NX39", b"NX39\x01\0\0\0\xff\xff\xff\xff"] {
            assert!(Graph::read(&b"x"[..], recipe, "", true).is_err());
        }
    }
    #[test]
    fn exact_stream_only() {
        let mut p = b"NX39".to_vec();
        let src = b"0123456789abcdef";
        let dst = b"1234ORTM";
        for n in [16u32, 8] {
            p.extend(n.to_le_bytes())
        }
        p.extend(Sha256::digest(dst));
        for n in [1u32, 1, 0, 4, 1, 4, 4] {
            p.extend(n.to_le_bytes())
        }
        p.extend(b"ORTM");
        let digest = format!("{:x}", Sha256::digest(src));
        assert!(Graph::read(&src[..], &p, &digest, true).is_ok());
        for bad in [
            &src[..15],
            b"0123456789abcdeF",
            b"0123456789abcdefg",
            b"0120456789abcdef",
        ] {
            assert!(Graph::read(bad, &p, &digest, true).is_err());
        }
        p[12] ^= 1;
        assert!(Graph::read(&src[..], &p, &digest, true).is_err());
    }
}
