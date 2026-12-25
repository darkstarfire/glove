//! Which HID interface is the configuration one, by its report descriptor.

/// The usage page and usage of the configuration interface.
const PAGE: u32 = 0xFF60;
const USAGE: u32 = 0x61;

/// Does this report descriptor open with the configuration collection? (HID 1.11, 6.2.2:
/// items of a prefix byte with tag, type and size, then the value.)
pub fn is_config(desc: &[u8]) -> bool {
    let (mut i, mut page, mut usage) = (0, 0u32, None);
    while i < desc.len() {
        let prefix = desc[i];
        // A long item: its size is in the next byte.
        if prefix == 0xFE {
            i += 3 + desc.get(i + 1).copied().unwrap_or(0) as usize;
            continue;
        }
        let size = [0, 1, 2, 4][(prefix & 3) as usize];
        let Some(bytes) = desc.get(i + 1..i + 1 + size) else { return false };
        let value = bytes.iter().rev().fold(0u32, |v, b| v << 8 | *b as u32);
        match prefix & 0xFC {
            0x04 => page = value,
            // The first usage before the collection; four bytes carry the page too.
            0x08 if usage.is_none() => usage = Some(if size == 4 { value } else { page << 16 | value }),
            // The first collection decides: this interface has only one.
            0xA0 => return usage == Some(PAGE << 16 | USAGE),
            _ => {}
        }
        i += 1 + size;
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The three interfaces of a silakka54 (the start of the typing ones).
    const CONFIG: &[u8] = &[
        0x06, 0x60, 0xff, 0x09, 0x61, 0xa1, 0x01, 0x09, 0x62, 0x15, 0x00, 0x26, 0xff, 0x00, 0x95, 0x20, 0x75, 0x08, 0x81, 0x02, 0x09, 0x63, 0x15,
        0x00, 0x26, 0xff, 0x00, 0x95, 0x20, 0x75, 0x08, 0x91, 0x02, 0xc0,
    ];
    const KEYS: &[u8] = &[0x05, 0x01, 0x09, 0x06, 0xa1, 0x01, 0x05, 0x07, 0x19, 0xe0, 0x29, 0xe7, 0x15, 0x00, 0x25, 0x01];
    const MOUSE: &[u8] = &[0x05, 0x01, 0x09, 0x02, 0xa1, 0x01, 0x85, 0x02, 0x09, 0x01, 0xa1, 0x00];

    #[test]
    fn only_the_configuration_interface() {
        assert!(is_config(CONFIG));
        assert!(!is_config(KEYS));
        assert!(!is_config(MOUSE));
    }

    #[test]
    fn broken_descriptors() {
        for n in 0..6 {
            assert!(!is_config(&CONFIG[..n]));
        }
        assert!(!is_config(&[0xFE]));
        assert!(!is_config(&[0xFE, 0xFF, 0x00, 0x06]));
        // The page of the interface in a later collection does not count.
        let mut both = KEYS.to_vec();
        both.extend_from_slice(CONFIG);
        assert!(!is_config(&both));
    }
}
