//! A minimal TrueType reader, just enough to embed a user-chosen font in a PDF: glyph lookup by
//! Unicode code point (cmap formats 4 and 12), advance widths and the metrics a font descriptor
//! needs. Every read is bounds-checked, so a damaged or hostile font fails cleanly.

use crate::typeset::Stroke;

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
    /// Where the outlines are: the tables `loca` and `glyf`, and whether `loca` has four bytes for each.
    outlines: Option<(usize, usize, bool)>,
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
            outlines: None,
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
        font.outlines = match (find(&font, b"loca"), find(&font, b"glyf")) {
            (Some(loca), Some(glyf)) => Some((loca, glyf, font.u16(head + 50) == Some(1))),
            _ => None,
        };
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

    /// `text` written from the origin as SVG path data, in sizes of its letters and y downwards. `None` if the font does
    /// not have one of its characters.
    pub fn written(&self, text: &str) -> Option<String> {
        let (mut path, mut x) = (String::new(), 0.0);
        for c in text.chars() {
            let glyph = self.glyph(c);
            // The space that does not break may be missing where the common one is not.
            let glyph = match (glyph, c) {
                (0, '\u{a0}') => self.glyph(' '),
                _ => glyph,
            };
            if glyph == 0 {
                return None;
            }
            for stroke in self.outline(glyph, 0)? {
                let at = |[u, v]: [f64; 2]| {
                    format!(
                        "{:.4} {:.4}",
                        x + u / self.units_per_em,
                        -v / self.units_per_em
                    )
                };
                path += &match stroke {
                    Stroke::Move(p) => format!("M{}", at(p)),
                    Stroke::Line(p) => format!("L{}", at(p)),
                    Stroke::Curve([a, b, p]) => format!("C{} {} {}", at(a), at(b), at(p)),
                    Stroke::Close => "Z".into(),
                };
            }
            x += f64::from(self.width(glyph)) / 1000.0;
        }
        Some(path)
    }

    /// The outline of a glyph in units of the font, y upwards. `depth` counts the glyphs it is a part of.
    fn outline(&self, glyph: u16, depth: usize) -> Option<Vec<Stroke>> {
        let (loca, glyf, long) = self.outlines?;
        let place = |k: usize| {
            if long {
                self.u32(loca + k * 4).map(|v| v as usize)
            } else {
                self.u16(loca + k * 2).map(|v| usize::from(v) * 2)
            }
        };
        let (from, to) = (place(glyph.into())?, place(usize::from(glyph) + 1)?);
        if to <= from {
            return Some(Vec::new());
        }
        let at = glyf.checked_add(from)?;
        let contours = self.u16(at)? as i16;
        match usize::try_from(contours) {
            Ok(contours) => self.simple(at + 10, contours),
            Err(_) if depth < 4 => self.composite(at + 10, depth),
            Err(_) => None,
        }
    }

    /// A glyph drawn by `contours` closed curves.
    fn simple(&self, at: usize, contours: usize) -> Option<Vec<Stroke>> {
        let ends: Vec<usize> = (0..contours)
            .map(|k| self.u16(at + k * 2).map(usize::from))
            .collect::<Option<_>>()?;
        let Some(count) = ends.last().map(|last| last + 1) else {
            return Some(Vec::new());
        };
        let mut read = at + contours * 2;
        read += 2 + usize::from(self.u16(read)?);
        let byte = |at: usize| self.data.get(at).copied();
        let mut flags = Vec::with_capacity(count);
        while flags.len() < count {
            let flag = byte(read)?;
            read += 1;
            let mut times = 1;
            if flag & 8 != 0 {
                times += usize::from(byte(read)?);
                read += 1;
            }
            flags.extend(std::iter::repeat_n(flag, times));
        }
        let mut axis = |short: u8, same: u8| -> Option<Vec<f64>> {
            let mut value = 0.0;
            flags[..count]
                .iter()
                .map(|flag| {
                    if flag & short != 0 {
                        let by = f64::from(byte(read)?);
                        read += 1;
                        value += if flag & same != 0 { by } else { -by };
                    } else if flag & same == 0 {
                        value += f64::from(self.u16(read)? as i16);
                        read += 2;
                    }
                    Some(value)
                })
                .collect()
        };
        let (xs, ys) = (axis(2, 16)?, axis(4, 32)?);
        let mut out = Vec::new();
        let mut from = 0;
        for end in ends {
            let points: Vec<(bool, [f64; 2])> = (from..=end)
                .map(|i| Some((flags.get(i)? & 1 != 0, [*xs.get(i)?, *ys.get(i)?])))
                .collect::<Option<_>>()?;
            from = end + 1;
            contour(&points, &mut out);
        }
        Some(out)
    }

    /// A glyph put together from others.
    fn composite(&self, mut at: usize, depth: usize) -> Option<Vec<Stroke>> {
        let mut out = Vec::new();
        loop {
            let (flags, glyph) = (self.u16(at)?, self.u16(at + 2)?);
            at += 4;
            let shift = if flags & 1 != 0 {
                at += 4;
                [self.u16(at - 4)? as i16, self.u16(at - 2)? as i16]
            } else {
                at += 2;
                let [x, y] = self.u16(at - 2)?.to_be_bytes();
                [x, y].map(|v| i16::from(v as i8))
            };
            // Parts placed by matching points are rare, and not drawn in the wrong place.
            if flags & 2 == 0 {
                return None;
            }
            let mut scales = |count: usize| -> Option<Vec<f64>> {
                at += count * 2;
                (0..count)
                    .map(|k| Some(f64::from(self.u16(at - (count - k) * 2)? as i16) / 16384.0))
                    .collect()
            };
            let [a, b, c, d] = if flags & 8 != 0 {
                let s = scales(1)?;
                [s[0], 0.0, 0.0, s[0]]
            } else if flags & 0x40 != 0 {
                let s = scales(2)?;
                [s[0], 0.0, 0.0, s[1]]
            } else if flags & 0x80 != 0 {
                let s = scales(4)?;
                [s[0], s[1], s[2], s[3]]
            } else {
                [1.0, 0.0, 0.0, 1.0]
            };
            let [e, f] = shift.map(f64::from);
            let part = self.outline(glyph, depth + 1)?;
            out.extend(
                part.into_iter()
                    .map(|s| s.map(|[x, y]| [a * x + c * y + e, b * x + d * y + f])),
            );
            if flags & 0x20 == 0 {
                return Some(out);
            }
        }
    }
}

/// Adds the closed curve through `points`, those off the curve being control points: between two of these lies one on it.
fn contour(points: &[(bool, [f64; 2])], out: &mut Vec<Stroke>) {
    let n = points.len();
    if n < 2 {
        return;
    }
    let middle = |a: [f64; 2], b: [f64; 2]| [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0];
    let first = points.iter().position(|(on, _)| *on);
    let start = first.map_or_else(|| middle(points[0].1, points[n - 1].1), |i| points[i].1);
    let after = first.map_or(0, |i| i + 1);
    out.push(Stroke::Move(start));
    let (mut at, mut control) = (start, None);
    let mut go = |control: Option<[f64; 2]>, to: [f64; 2]| {
        out.push(match control {
            Some(by) => Stroke::bend(at, by, to),
            None => Stroke::Line(to),
        });
        at = to;
    };
    for k in 0..n - usize::from(first.is_some()) {
        let (on, p) = points[(after + k) % n];
        if on {
            go(control.take(), p);
        } else if let Some(before) = control.replace(p) {
            go(Some(before), middle(before, p));
        }
    }
    if control.is_some() {
        go(control, start);
    }
    out.push(Stroke::Close);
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
