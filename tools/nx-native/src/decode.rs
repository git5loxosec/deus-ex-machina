//! Exact greedy decoding for the digest-pinned Marian output. An independent
//! maximum per lane avoids a 65k-element chain of dependent index lookups.
//! Never select the padding token. Reject invalid logits, even off the peak.
fn best(logits: &[f32]) -> i32 {
    const LANES: usize = 8;
    let mut peak = [f32::NEG_INFINITY; LANES];
    let mut pos = [0u32; LANES];
    let mut valid = [true; LANES];
    for (i, block) in logits.chunks_exact(LANES).enumerate() {
        for j in 0..LANES {
            let x = block[j];
            valid[j] &= x.is_finite();
            if x > peak[j] {
                peak[j] = x;
                pos[j] = (i * LANES + j) as u32;
            }
        }
    }
    if valid.contains(&false) {
        return -1;
    }
    let mut top = 0;
    for j in 1..LANES {
        if peak[j] > peak[top] || (peak[j] == peak[top] && pos[j] < pos[top]) {
            top = j;
        }
    }
    pos[top] as i32
}

/// # Safety
/// Caller provides 65,001 contiguous CPU f32 elements checked by nx_floats.
/// The last is padding and has never participated in decoding.
#[no_mangle]
pub(crate) unsafe extern "C" fn dem_nx_token(logits: *const f32) -> i32 {
    if logits.is_null() {
        return -1;
    }
    best(unsafe { std::slice::from_raw_parts(logits, 65_000) })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact_greedy() {
        let mut xs = vec![-4.; 65001];
        xs[65000] = f32::NAN;
        assert_eq!(unsafe { dem_nx_token(xs.as_ptr()) }, 0);
        xs[24] = 0.;
        xs[15] = -0.;
        assert_eq!(unsafe { dem_nx_token(xs.as_ptr()) }, 15);
        xs[64999] = 12.;
        assert_eq!(unsafe { dem_nx_token(xs.as_ptr()) }, 64999);
        for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            xs[124] = bad;
            assert_eq!(unsafe { dem_nx_token(xs.as_ptr()) }, -1);
        }
        for stride in [3, 17, 127, 1477, 78943] {
            for (i, x) in xs[..65000].iter_mut().enumerate() {
                *x = ((i as u64 * stride + 135) % 10301) as f32;
            }
            let old = (0..65000).fold(0, |j, i| if xs[i] > xs[j] { i } else { j });
            assert_eq!(best(&xs[..65000]), old as i32);
        }
    }
}
