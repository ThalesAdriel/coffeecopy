//! Validation of clipboard bitmaps (CF_DIB). The header comes from another program, so the
//! sizes it announces must be checked before GDI reads the pixels.

pub struct Dib {
    pub width: i32,
    /// Always positive (top-down bitmaps store it negative)
    pub height: i32,
    /// Where the pixels start
    pub offset: usize,
}

/// Returns the layout of an uncompressed bitmap, or `None` if the header is invalid or
/// announces more pixels than the buffer holds.
pub fn parse(b: &[u8]) -> Option<Dib> {
    let u32_at = |p: usize| Some(u32::from_le_bytes(b.get(p..p + 4)?.try_into().ok()?));
    let header = u32_at(0)? as usize;
    if header < 40 || header > b.len() {
        return None;
    }
    let width = u32_at(4)? as i32;
    let height = (u32_at(8)? as i32).checked_abs()?;
    if width <= 0 || height == 0 {
        return None;
    }
    let bpp = u16::from_le_bytes(b.get(14..16)?.try_into().ok()?) as u64;
    // color masks follow a 40-byte header; newer headers already include them
    let masks = match (u32_at(16)?, bpp) {
        (0, 1 | 4 | 8 | 16 | 24 | 32) => 0, // BI_RGB
        (3, 16 | 32) => 12,                 // BI_BITFIELDS
        (6, 16 | 32) => 16,                 // BI_ALPHABITFIELDS
        _ => return None,
    };
    let masks = if header == 40 { masks } else { 0 };
    let used = u32_at(32)? as u64;
    let colors = if used == 0 && bpp <= 8 { 1 << bpp } else { used };
    let offset = header as u64 + masks + colors * 4;
    let stride = (width as u64 * bpp).div_ceil(32) * 4;
    let end = stride.checked_mul(height as u64)?.checked_add(offset)?;
    if end > b.len() as u64 {
        return None;
    }
    Some(Dib { width, height, offset: offset as usize })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dib(w: i32, h: i32, bpp: u16, comp: u32, used: u32, body: usize) -> Vec<u8> {
        let mut b = vec![0u8; 40 + body];
        b[0..4].copy_from_slice(&40u32.to_le_bytes());
        b[4..8].copy_from_slice(&w.to_le_bytes());
        b[8..12].copy_from_slice(&h.to_le_bytes());
        b[12..14].copy_from_slice(&1u16.to_le_bytes());
        b[14..16].copy_from_slice(&bpp.to_le_bytes());
        b[16..20].copy_from_slice(&comp.to_le_bytes());
        b[32..36].copy_from_slice(&used.to_le_bytes());
        b
    }

    #[test]
    fn valid_bitmaps() {
        let d = parse(&dib(2, 3, 32, 0, 0, 24)).unwrap();
        assert_eq!((d.width, d.height, d.offset), (2, 3, 40));
        assert_eq!(parse(&dib(2, -3, 32, 0, 0, 24)).unwrap().height, 3); // top-down
        assert_eq!(parse(&dib(2, 3, 32, 3, 0, 12 + 24)).unwrap().offset, 52); // color masks
        assert_eq!(parse(&dib(1, 1, 8, 0, 0, 1024 + 4)).unwrap().offset, 40 + 1024); // palette
        assert!(parse(&dib(3, 2, 24, 0, 0, 24)).is_some()); // 9-byte rows padded to 12
    }

    #[test]
    fn malformed_bitmaps_are_rejected() {
        assert!(parse(&[]).is_none());
        assert!(parse(&[40, 0, 0, 0]).is_none());
        assert!(parse(&dib(2, 3, 32, 0, 0, 23)).is_none()); // one byte short
        assert!(parse(&dib(3, 2, 24, 0, 0, 18)).is_none()); // rows without padding
        assert!(parse(&dib(i32::MAX, i32::MAX, 32, 0, 0, 64)).is_none());
        assert!(parse(&dib(1, i32::MIN, 32, 0, 0, 64)).is_none());
        assert!(parse(&dib(0, 1, 32, 0, 0, 64)).is_none());
        assert!(parse(&dib(-1, 1, 32, 0, 0, 64)).is_none());
        assert!(parse(&dib(1, 1, 32, 0, u32::MAX, 64)).is_none()); // huge palette
        assert!(parse(&dib(1, 1, 7, 0, 0, 1024)).is_none());
        assert!(parse(&dib(1, 1, 32, 4, 0, 64)).is_none()); // JPEG
        let mut b = dib(1, 1, 32, 0, 0, 64);
        b[0..4].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(parse(&b).is_none());
    }
}
