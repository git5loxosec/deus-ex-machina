//! Static offsets only. The original, verified vocabulary remains authoritative.
//! Tokenizers can emit the original spelling of unknown source pieces, so a
//! source ID alone is never sufficient evidence for a Marian vocabulary ID.
use super::*;
const N: usize = 65001;
const INDEX: &[u8; 6 * N + 2 * 32000] = include_bytes!("../graphs39/vocab.idx");
fn small(at: usize) -> u16 {
    u16::from_le_bytes([INDEX[at], INDEX[at + 1]])
}
pub struct Lexicon(pub Vec<u8>);
impl Lexicon {
    pub fn word(&self, k: usize) -> Result<String> {
        if k >= N {
            return Err("bad vocabulary id".into());
        }
        let v = u32::from_le_bytes(INDEX[k * 4..k * 4 + 4].try_into()?);
        let start = (v & 0xffffff) as usize;
        let end = start + (v >> 24) as usize;
        Ok(serde_json::from_slice(
            self.0.get(start..end).ok_or("invalid vocabulary range")?,
        )?)
    }
    pub fn id(&self, source: u32, word: &str) -> Result<i64> {
        if source < 32000 {
            let id = small(N * 6 + 2 * source as usize);
            if id != u16::MAX && self.word(id as usize)? == word {
                return Ok(i64::from(id));
            }
        }
        let (mut lo, mut hi) = (0, N);
        while lo < hi {
            let mid = lo + (hi - lo) / 2;
            let id = small(N * 4 + mid * 2);
            match self.word(id as usize)?.as_str().cmp(word) {
                std::cmp::Ordering::Equal => return Ok(i64::from(id)),
                std::cmp::Ordering::Less => lo = mid + 1,
                std::cmp::Ordering::Greater => hi = mid,
            }
        }
        Err("unknown".into())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn invalid_index_is_rejected() {
        let dict = Lexicon(Vec::new());
        assert!(dict.word(usize::MAX).is_err());
        assert!(dict.id(0, "no").is_err());
    }
    #[test]
    #[ignore = "needs official assets"]
    fn compare_all_words() {
        let bytes = std::fs::read(
            Path::new(&std::env::var_os("DEM_NX_ASSETS").unwrap()).join("vocab.json"),
        )
        .unwrap();
        let map: std::collections::HashMap<String, usize> = serde_json::from_slice(&bytes).unwrap();
        let dict = Lexicon(bytes);
        assert_eq!(map.len(), N);
        for (word, id) in map {
            assert_eq!(dict.word(id).unwrap(), word);
            assert_eq!(dict.id(u32::MAX, &word).unwrap(), id as i64);
        }
        assert!(dict.id(0, "not a word in this vocabulary").is_err());
    }
}
