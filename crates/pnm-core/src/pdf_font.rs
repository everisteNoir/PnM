//! A minimal TrueType reader, just enough to embed a user-chosen font in a PDF: glyph lookup by
//! Unicode code point (cmap formats 4 and 12), advance widths and the metrics a font descriptor
//! needs. Every read is bounds-checked, so a damaged or hostile font fails cleanly.

/// Largest font file accepted (it is embedded whole).
pub const MAX_FONT_BYTES: usize = 8 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq)]
pub struct TrueType {
    data: Vec<u8>,
    units_per_em: f64,
    glyph_count: u16,
    metric_count: u16,
    hmtx: usize,
    cmap: usize,
    /// Font bounding box, ascent and descent in 1/1000 em.
    pub bbox: [i32; 4],
    pub ascent: i32,
    pub descent: i32,
}

impl TrueType {
    pub fn parse(data: Vec<u8>) -> Result<Self, String> {
        if data.len() > MAX_FONT_BYTES {
            return Err("font file is too large to embed".into());
        }
        let mut font = Self {
            data,
            units_per_em: 1000.0,
            glyph_count: 0,
            metric_count: 0,
            hmtx: 0,
            cmap: 0,
            bbox: [0; 4],
            ascent: 800,
            descent: -200,
        };
        // Only plain TrueType outlines can be embedded as FontFile2.
        match font.u32(0) {
            Some(0x0001_0000) | Some(0x7472_7565) => {}
            Some(0x4F54_544F) => {
                return Err("OpenType (CFF) fonts are not supported; use a .ttf file".into())
            }
            _ => return Err("not a TrueType font file".into()),
        }
        let tables = font.u16(4).ok_or("truncated font")? as usize;
        let find = |font: &Self, tag: &[u8; 4]| -> Option<usize> {
            (0..tables).find_map(|i| {
                let entry = 12 + i * 16;
                (font.data.get(entry..entry + 4)? == tag)
                    .then(|| font.u32(entry + 8).map(|o| o as usize))
                    .flatten()
            })
        };
        let head = find(&font, b"head").ok_or("font has no head table")?;
        let hhea = find(&font, b"hhea").ok_or("font has no hhea table")?;
        let maxp = find(&font, b"maxp").ok_or("font has no maxp table")?;
        font.hmtx = find(&font, b"hmtx").ok_or("font has no hmtx table")?;
        font.cmap = find(&font, b"cmap").ok_or("font has no cmap table")?;
        let upm = font.u16(head + 18).ok_or("truncated head table")?;
        if upm == 0 {
            return Err("font has no unit size".into());
        }
        font.units_per_em = f64::from(upm);
        let scaled = |font: &Self, at: usize| -> Option<i32> {
            let v = font.u16(at)? as i16;
            Some((f64::from(v) * 1000.0 / font.units_per_em).round() as i32)
        };
        let mut bbox = [0; 4];
        for (i, slot) in bbox.iter_mut().enumerate() {
            *slot = scaled(&font, head + 36 + i * 2).ok_or("truncated head table")?;
        }
        font.bbox = bbox;
        font.ascent = scaled(&font, hhea + 4).unwrap_or(800);
        font.descent = scaled(&font, hhea + 6).unwrap_or(-200);
        font.metric_count = font.u16(hhea + 34).ok_or("truncated hhea table")?;
        font.glyph_count = font.u16(maxp + 4).ok_or("truncated maxp table")?;
        if font.metric_count == 0 || font.glyph_count == 0 {
            return Err("font has no glyphs".into());
        }
        font.subtable().ok_or("font has no Unicode character map")?;
        Ok(font)
    }

    pub fn bytes(&self) -> &[u8] {
        &self.data
    }

    fn u16(&self, at: usize) -> Option<u16> {
        let b = self.data.get(at..at + 2)?;
        Some(u16::from_be_bytes([b[0], b[1]]))
    }

    fn u32(&self, at: usize) -> Option<u32> {
        let b = self.data.get(at..at + 4)?;
        Some(u32::from_be_bytes([b[0], b[1], b[2], b[3]]))
    }

    /// Offset of the best Unicode character map subtable.
    fn subtable(&self) -> Option<usize> {
        let count = self.u16(self.cmap + 2)? as usize;
        let mut best: Option<(u8, usize)> = None;
        for i in 0..count {
            let record = self.cmap + 4 + i * 8;
            let (platform, encoding) = (self.u16(record)?, self.u16(record + 2)?);
            let offset = self.cmap + self.u32(record + 4)? as usize;
            let format = self.u16(offset)?;
            let rank = match (platform, encoding, format) {
                (3, 10, 12) | (0, 4 | 6, 12) => 3,
                (3, 1, 4) | (0, _, 4) => 2,
                _ => continue,
            };
            if best.is_none_or(|(r, _)| rank > r) {
                best = Some((rank, offset));
            }
        }
        best.map(|(_, offset)| offset)
    }

    /// The glyph for a character, or 0 (`.notdef`) when the font has none.
    pub fn glyph(&self, c: char) -> u16 {
        self.lookup(c as u32).unwrap_or(0)
    }

    fn lookup(&self, code: u32) -> Option<u16> {
        let table = self.subtable()?;
        match self.u16(table)? {
            4 => {
                if code > 0xFFFF {
                    return None;
                }
                let segments = (self.u16(table + 6)? / 2) as usize;
                let ends = table + 14;
                let starts = ends + segments * 2 + 2;
                let deltas = starts + segments * 2;
                let ranges = deltas + segments * 2;
                for i in 0..segments {
                    let end = u32::from(self.u16(ends + i * 2)?);
                    if code > end {
                        continue;
                    }
                    let start = u32::from(self.u16(starts + i * 2)?);
                    if code < start {
                        return None;
                    }
                    let delta = self.u16(deltas + i * 2)?;
                    let range = self.u16(ranges + i * 2)? as usize;
                    let gid = if range == 0 {
                        (code as u16).wrapping_add(delta)
                    } else {
                        let at = ranges + i * 2 + range + (code - start) as usize * 2;
                        let raw = self.u16(at)?;
                        if raw == 0 {
                            return None;
                        }
                        raw.wrapping_add(delta)
                    };
                    return (gid != 0 && gid < self.glyph_count).then_some(gid);
                }
                None
            }
            12 => {
                let groups = self.u32(table + 12)? as usize;
                for i in 0..groups.min(65_536) {
                    let at = table + 16 + i * 12;
                    let (start, end, first) = (self.u32(at)?, self.u32(at + 4)?, self.u32(at + 8)?);
                    if (start..=end).contains(&code) {
                        let gid = first.checked_add(code - start)?;
                        return (gid != 0 && gid < u32::from(self.glyph_count))
                            .then_some(gid as u16);
                    }
                }
                None
            }
            _ => None,
        }
    }

    /// Advance width of a glyph in 1/1000 em.
    pub fn width(&self, glyph: u16) -> i32 {
        let index = glyph.min(self.metric_count.saturating_sub(1)) as usize;
        let advance = self.u16(self.hmtx + index * 4).unwrap_or(0);
        (f64::from(advance) * 1000.0 / self.units_per_em).round() as i32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn garbage_and_truncated_fonts_are_rejected_without_panicking() {
        assert!(TrueType::parse(vec![]).is_err());
        assert!(TrueType::parse(vec![1, 2, 3, 4, 5, 6, 7, 8]).is_err());
        let mut header = vec![0, 1, 0, 0, 0, 40];
        header.resize(200, 0xFF);
        assert!(TrueType::parse(header).is_err());
        assert!(TrueType::parse(b"OTTO\0\0\0\0".to_vec()).is_err());
    }
}

#[cfg(test)]
mod system_font_check {
    use super::*;

    /// Run by hand with a real font: `PNM_TEST_FONT=path cargo test -p pnm-core real_font -- --nocapture`.
    #[test]
    fn real_font_maps_glyphs_and_widths_when_one_is_provided() {
        let Ok(path) = std::env::var("PNM_TEST_FONT") else {
            return;
        };
        let font = TrueType::parse(std::fs::read(path).unwrap()).unwrap();
        let a = font.glyph('A');
        let e = font.glyph('é');
        assert!(a != 0 && e != 0 && a != e);
        assert!(font.width(a) > 300 && font.width(a) < 1200);
        assert_eq!(font.glyph('\u{10FFFF}'), 0);
    }
}
