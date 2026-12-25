//! Reads a firmware file (UF2) for the RP2040, the only chip written here. Everything is
//! checked before anything is written: a file cut, of another chip or with places outside
//! the flash is refused.

use std::path::Path;

const BLOCK: usize = 512;
const PAYLOAD: usize = 256;
const MAGIC: [u32; 3] = [0x0A32_4655, 0x9E5D_5157, 0x0AB1_6F30];
const RP2040: u32 = 0xE48B_FF56;
const FLASH: u32 = 0x1000_0000;
/// The most the chip can address.
const FLASH_SIZE: u32 = 16 << 20;
const HAS_FAMILY: u32 = 0x2000;
/// Extra notes after the content, which the chip ignores.
const HAS_NOTES: u32 = 0x8000;
/// Twice the flash: each block carries half of its size.
const MOST: u64 = 2 * FLASH_SIZE as u64;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refused {
    NotUf2,
    /// Blocks are missing, or the file is cut.
    Incomplete,
    /// The number of the family of the chip, when it says one.
    OtherChip(Option<u32>),
    /// It writes outside the flash (a program to be run from the memory, for one).
    Outside,
    /// The same block or the same place twice.
    Repeated,
    /// Nothing at the start of the flash: the chip would not start.
    NoStart,
    Damaged,
    TooBig,
    Io(String),
}

/// A firmware that passed every check.
#[derive(Clone, PartialEq, Eq)]
pub struct Image {
    /// The file as it was read: this is what is written, not the file read again.
    bytes: Vec<u8>,
    /// The content in the order of the flash.
    flash: Vec<u8>,
}

impl std::fmt::Debug for Image {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "Image({} bytes)", self.flash.len())
    }
}

/// The sum the chip makes of its first 252 bytes before running them (CRC-32/MPEG-2).
fn crc(b: &[u8]) -> u32 {
    b.iter().fold(!0u32, |c, b| (0..8).fold(c ^ (*b as u32) << 24, |c, _| if c >> 31 != 0 { c << 1 ^ 0x04C1_1DB7 } else { c << 1 }))
}

impl Image {
    pub fn load(path: &Path) -> Result<Self, Refused> {
        use std::io::Read;
        let io = |e: std::io::Error| Refused::Io(e.to_string());
        let f = std::fs::File::open(path).map_err(io)?;
        if !f.metadata().map_err(io)?.is_file() {
            return Err(Refused::NotUf2);
        }
        let mut b = Vec::new();
        f.take(MOST + 1).read_to_end(&mut b).map_err(io)?;
        Self::parse(b)
    }

    pub fn parse(bytes: Vec<u8>) -> Result<Self, Refused> {
        let word = |b: &[u8], i: usize| u32::from_le_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]]);
        if bytes.len() < 8 || [word(&bytes, 0), word(&bytes, 4)] != MAGIC[..2] {
            return Err(Refused::NotUf2);
        }
        if bytes.len() as u64 > MOST {
            return Err(Refused::TooBig);
        }
        if bytes.len() % BLOCK != 0 {
            return Err(Refused::Incomplete);
        }
        let total = bytes.len() / BLOCK;
        let mut seen = vec![false; total];
        let mut places: Vec<(u32, usize)> = Vec::with_capacity(total);
        for (i, b) in bytes.chunks_exact(BLOCK).enumerate() {
            if [word(b, 0), word(b, 4), word(b, BLOCK - 4)] != MAGIC {
                return Err(Refused::Damaged);
            }
            let (flags, at, size, n, of, family) = (word(b, 8), word(b, 12), word(b, 16), word(b, 20) as usize, word(b, 24) as usize, word(b, 28));
            // Who it is for comes first: the rest depends on the chip.
            if flags & HAS_FAMILY == 0 {
                return Err(Refused::OtherChip(None));
            }
            if family != RP2040 {
                return Err(Refused::OtherChip(Some(family)));
            }
            if flags & !(HAS_FAMILY | HAS_NOTES) != 0 || size as usize != PAYLOAD {
                return Err(Refused::Damaged);
            }
            if of > total {
                return Err(Refused::Incomplete);
            }
            if of < total || n >= total {
                return Err(Refused::Damaged);
            }
            if std::mem::replace(&mut seen[n], true) {
                return Err(Refused::Repeated);
            }
            if at.checked_sub(FLASH).is_none_or(|o| o > FLASH_SIZE - PAYLOAD as u32) {
                return Err(Refused::Outside);
            }
            if at % PAYLOAD as u32 != 0 {
                return Err(Refused::Damaged);
            }
            places.push((at, i));
        }
        places.sort_unstable();
        if places.windows(2).any(|w| w[0].0 == w[1].0) {
            return Err(Refused::Repeated);
        }
        if places[0].0 != FLASH {
            return Err(Refused::NoStart);
        }
        let flash: Vec<u8> = places.iter().flat_map(|(_, i)| &bytes[i * BLOCK + 32..][..PAYLOAD]).copied().collect();
        if crc(&flash[..252]) != word(&flash, 252) {
            return Err(Refused::Damaged);
        }
        Ok(Self { bytes, flash })
    }

    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }

    /// How much of the flash it takes.
    pub fn size(&self) -> usize {
        self.flash.len()
    }

    /// Does it carry the number of this model? Yes is a good sign; no says nothing.
    pub fn is_for(&self, uid: u64) -> bool {
        let id = uid.to_le_bytes();
        self.flash.windows(8).any(|w| w == id)
    }
}

/// A firmware for the tests and the fake keyboard: it does nothing, but passes the checks.
pub fn sample(uid: u64, pages: usize) -> Vec<u8> {
    let mut flash = vec![0x5A; pages.max(2) * PAYLOAD];
    flash[300..308].copy_from_slice(&uid.to_le_bytes());
    let sum = crc(&flash[..252]);
    flash[252..256].copy_from_slice(&sum.to_le_bytes());
    let total = flash.len() / PAYLOAD;
    let mut out = Vec::with_capacity(total * BLOCK);
    for (i, page) in flash.chunks_exact(PAYLOAD).enumerate() {
        let head = [MAGIC[0], MAGIC[1], HAS_FAMILY, FLASH + (i * PAYLOAD) as u32, PAYLOAD as u32, i as u32, total as u32, RP2040];
        out.extend(head.iter().flat_map(|v| v.to_le_bytes()));
        out.extend(page);
        out.resize((i + 1) * BLOCK - 4, 0);
        out.extend(MAGIC[2].to_le_bytes());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const UID: u64 = 0x1122_3344_5566_7788;

    fn with(change: impl FnOnce(&mut Vec<u8>)) -> Result<Image, Refused> {
        let mut b = sample(UID, 8);
        change(&mut b);
        Image::parse(b)
    }

    /// Word `w` of block `b` becomes `v`.
    fn set(b: usize, w: usize, v: u32) -> Result<Image, Refused> {
        with(|f| f[b * BLOCK + w * 4..][..4].copy_from_slice(&v.to_le_bytes()))
    }

    #[test]
    fn good_files() {
        assert_eq!(crc(b"123456789"), 0x0376_E6E7);
        let i = with(|_| ()).unwrap();
        assert_eq!((i.size(), i.bytes().len()), (8 * 256, 8 * 512));
        assert!(i.is_for(UID) && !i.is_for(1));
        // In any order, as the chip takes them.
        let turned = with(|f| *f = f.chunks_exact(BLOCK).rev().flatten().copied().collect()).unwrap();
        assert_eq!(turned.flash, i.flash);
        // With a hole, and the extra notes.
        assert!(set(7, 3, FLASH + 0x10_0000).is_ok());
        assert!(set(3, 2, HAS_FAMILY | HAS_NOTES).is_ok());
    }

    #[test]
    fn refused_files() {
        use Refused::*;
        assert_eq!(Image::parse(Vec::new()), Err(NotUf2));
        assert_eq!(Image::parse(b"\x7fELF and more".to_vec()), Err(NotUf2));
        assert_eq!(with(|f| f.truncate(f.len() - 1)), Err(Incomplete));
        assert_eq!(with(|f| f.truncate(f.len() - BLOCK)), Err(Incomplete));
        assert_eq!(with(|f| drop(f.drain(BLOCK..2 * BLOCK))), Err(Incomplete));
        // Other chips: RP2350, ATSAMD51, none.
        assert_eq!(set(0, 7, 0xE48B_FF59), Err(OtherChip(Some(0xE48B_FF59))));
        assert_eq!(set(4, 7, 0x5511_4460), Err(OtherChip(Some(0x5511_4460))));
        assert_eq!(set(0, 2, 0), Err(OtherChip(None)));
        // The memory, the end of the flash, before it.
        for at in [0x2000_0000, FLASH + FLASH_SIZE, FLASH + FLASH_SIZE - 128, FLASH - 256, u32::MAX - 255, 0] {
            assert_eq!(set(2, 3, at), Err(Outside), "{at:x}");
        }
        assert_eq!(set(2, 3, FLASH + 256), Err(Repeated));
        assert_eq!(set(2, 5, 1), Err(Repeated));
        assert_eq!(set(0, 3, FLASH + 0x1000), Err(NoStart));
        for (w, v) in [(0, 0), (1, 0), (127, 0), (2, HAS_FAMILY | 1), (4, 476), (3, FLASH + 513), (5, 8), (6, 7)] {
            assert_eq!(set(3, w, v), Err(Damaged), "{w}");
        }
        assert_eq!(set(3, 6, 9), Err(Incomplete));
        // One changed byte in what starts the chip.
        assert_eq!(with(|f| f[40] ^= 1), Err(Damaged));
        assert_eq!(with(|f| f.resize(MOST as usize + BLOCK, 0)), Err(TooBig));
    }

    /// No file, however broken, stops the program.
    #[test]
    fn noise() {
        let mut r = 7u32;
        for _ in 0..4000 {
            let _ = with(|f| {
                for _ in 0..3 {
                    r = r.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                    let at = (r >> 8) as usize % f.len();
                    f[at] = r as u8;
                }
                if r % 5 == 0 {
                    f.truncate((r >> 4) as usize % f.len());
                }
            });
        }
    }
}
