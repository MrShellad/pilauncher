//! Pure, zero-IO Minecraft `level.dat` (GZip + big-endian Java NBT) metadata reader (**L2 pure core**).
//!
//! Extracts only `Data.LevelName` and `Data.Version.Name` with strict size/depth bounds so
//! malformed or adversarial NBT files can never panic or exhaust memory.

use std::io::Read;

use flate2::read::GzDecoder;

const MAX_DECOMPRESSED_BYTES: u64 = 4 * 1024 * 1024;
const MAX_NBT_DEPTH: usize = 32;

/// Lightweight world metadata parsed from `saves/<world>/level.dat`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ParsedLevelDat {
    /// Human-readable world name (`Data.LevelName`).
    pub level_name: Option<String>,
    /// Last-opened Minecraft version string (`Data.Version.Name`, e.g. `"1.21.4"`).
    pub version_name: Option<String>,
}

/// Parses raw bytes of a Minecraft `level.dat` file (supports both GZip-compressed and raw NBT).
pub fn parse_level_dat_bytes(raw: &[u8]) -> Option<ParsedLevelDat> {
    if raw.len() < 4 {
        return None;
    }

    let nbt_bytes: Vec<u8> = if raw[0] == 0x1F && raw[1] == 0x8B {
        let mut decoder = GzDecoder::new(raw).take(MAX_DECOMPRESSED_BYTES + 1);
        let mut buf = Vec::new();
        decoder.read_to_end(&mut buf).ok()?;
        if buf.len() as u64 > MAX_DECOMPRESSED_BYTES {
            return None;
        }
        buf
    } else {
        if raw.len() as u64 > MAX_DECOMPRESSED_BYTES {
            return None;
        }
        raw.to_vec()
    };

    let mut cur = NbtCursor::new(&nbt_bytes);
    // Root tag must be TAG_Compound (10).
    let root_tag = cur.read_u8()?;
    if root_tag != 10 {
        return None;
    }
    let _root_name = cur.read_string()?;

    let mut out = ParsedLevelDat::default();
    parse_root_compound(&mut cur, &mut out, 0)?;
    if out.level_name.is_none() && out.version_name.is_none() {
        None
    } else {
        Some(out)
    }
}

fn parse_root_compound(
    cur: &mut NbtCursor<'_>,
    out: &mut ParsedLevelDat,
    depth: usize,
) -> Option<()> {
    if depth > MAX_NBT_DEPTH {
        return None;
    }
    loop {
        let tag = cur.read_u8()?;
        if tag == 0 {
            return Some(());
        }
        let name = cur.read_string()?;
        if tag == 10 && name == "Data" {
            parse_data_compound(cur, out, depth + 1)?;
        } else {
            skip_payload(cur, tag, depth + 1)?;
        }
    }
}

fn parse_data_compound(
    cur: &mut NbtCursor<'_>,
    out: &mut ParsedLevelDat,
    depth: usize,
) -> Option<()> {
    if depth > MAX_NBT_DEPTH {
        return None;
    }
    loop {
        let tag = cur.read_u8()?;
        if tag == 0 {
            return Some(());
        }
        let name = cur.read_string()?;
        match (tag, name.as_str()) {
            (8, "LevelName") => {
                let s = cur.read_string()?;
                let trimmed = s.trim();
                if !trimmed.is_empty() {
                    out.level_name = Some(trimmed.to_owned());
                }
            }
            (10, "Version") => {
                parse_version_compound(cur, out, depth + 1)?;
            }
            _ => {
                skip_payload(cur, tag, depth + 1)?;
            }
        }
    }
}

fn parse_version_compound(
    cur: &mut NbtCursor<'_>,
    out: &mut ParsedLevelDat,
    depth: usize,
) -> Option<()> {
    if depth > MAX_NBT_DEPTH {
        return None;
    }
    loop {
        let tag = cur.read_u8()?;
        if tag == 0 {
            return Some(());
        }
        let name = cur.read_string()?;
        if tag == 8 && name == "Name" {
            let s = cur.read_string()?;
            let trimmed = s.trim();
            if !trimmed.is_empty() {
                out.version_name = Some(trimmed.to_owned());
            }
        } else {
            skip_payload(cur, tag, depth + 1)?;
        }
    }
}

fn skip_payload(cur: &mut NbtCursor<'_>, tag: u8, depth: usize) -> Option<()> {
    if depth > MAX_NBT_DEPTH {
        return None;
    }
    match tag {
        1 => cur.skip(1),
        2 => cur.skip(2),
        3 => cur.skip(4),
        4 => cur.skip(8),
        5 => cur.skip(4),
        6 => cur.skip(8),
        7 => {
            let len = cur.read_i32()?;
            if len < 0 {
                return None;
            }
            cur.skip(len as usize)
        }
        8 => {
            let len = cur.read_u16()? as usize;
            cur.skip(len)
        }
        9 => {
            let elem_tag = cur.read_u8()?;
            let len = cur.read_i32()?;
            if len < 0 {
                return None;
            }
            for _ in 0..(len as usize) {
                skip_payload(cur, elem_tag, depth + 1)?;
            }
            Some(())
        }
        10 => loop {
            let child_tag = cur.read_u8()?;
            if child_tag == 0 {
                return Some(());
            }
            let name_len = cur.read_u16()? as usize;
            cur.skip(name_len)?;
            skip_payload(cur, child_tag, depth + 1)?;
        },
        11 => {
            let len = cur.read_i32()?;
            if len < 0 {
                return None;
            }
            cur.skip((len as usize).checked_mul(4)?)
        }
        12 => {
            let len = cur.read_i32()?;
            if len < 0 {
                return None;
            }
            cur.skip((len as usize).checked_mul(8)?)
        }
        _ => None,
    }
}

struct NbtCursor<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> NbtCursor<'a> {
    const fn new(data: &'a [u8]) -> Self {
        Self { data, pos: 0 }
    }

    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let end = self.pos.checked_add(n)?;
        let slice = self.data.get(self.pos..end)?;
        self.pos = end;
        Some(slice)
    }

    fn skip(&mut self, n: usize) -> Option<()> {
        let end = self.pos.checked_add(n)?;
        if end > self.data.len() {
            return None;
        }
        self.pos = end;
        Some(())
    }

    fn read_u8(&mut self) -> Option<u8> {
        Some(self.take(1)?[0])
    }

    fn read_u16(&mut self) -> Option<u16> {
        let b = self.take(2)?;
        Some(u16::from_be_bytes([b[0], b[1]]))
    }

    fn read_i32(&mut self) -> Option<i32> {
        let b = self.take(4)?;
        Some(i32::from_be_bytes([b[0], b[1], b[2], b[3]]))
    }

    fn read_string(&mut self) -> Option<String> {
        let len = self.read_u16()? as usize;
        let bytes = self.take(len)?;
        Some(String::from_utf8_lossy(bytes).into_owned())
    }
}

#[cfg(test)]
#[allow(clippy::expect_used)]
mod tests {
    use std::io::Write;

    use flate2::{Compression, write::GzEncoder};

    use super::*;

    fn push_nbt_string(buf: &mut Vec<u8>, s: &str) {
        buf.extend_from_slice(&(s.len() as u16).to_be_bytes());
        buf.extend_from_slice(s.as_bytes());
    }

    #[test]
    fn parses_gzipped_level_dat_name_and_version() {
        let mut nbt = Vec::new();
        // Root Compound ""
        nbt.push(10);
        push_nbt_string(&mut nbt, "");
        // Compound "Data"
        nbt.push(10);
        push_nbt_string(&mut nbt, "Data");
        // Int "DataVersion" (skipped cleanly)
        nbt.push(3);
        push_nbt_string(&mut nbt, "DataVersion");
        nbt.extend_from_slice(&3955_i32.to_be_bytes());
        // String "LevelName"
        nbt.push(8);
        push_nbt_string(&mut nbt, "LevelName");
        push_nbt_string(&mut nbt, "我的生存世界");
        // Compound "Version"
        nbt.push(10);
        push_nbt_string(&mut nbt, "Version");
        nbt.push(8);
        push_nbt_string(&mut nbt, "Name");
        push_nbt_string(&mut nbt, "1.21.4");
        nbt.push(0); // end Version
        nbt.push(0); // end Data
        nbt.push(0); // end Root

        let mut enc = GzEncoder::new(Vec::new(), Compression::default());
        enc.write_all(&nbt).expect("gzip write");
        let gz = enc.finish().expect("gzip finish");

        let parsed = parse_level_dat_bytes(&gz).expect("parse level.dat");
        assert_eq!(parsed.level_name.as_deref(), Some("我的生存世界"));
        assert_eq!(parsed.version_name.as_deref(), Some("1.21.4"));
    }
}
