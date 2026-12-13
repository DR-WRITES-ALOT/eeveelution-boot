pub const SPRITE_DRONE: usize = 0;
pub const SPRITE_AMBER_DRONE: usize = 1;
pub const SPRITE_CYAN_DRONE: usize = 2;
pub const SPRITE_AMBER_CRYSTAL: usize = 3;
pub const SPRITE_CYAN_CRYSTAL: usize = 4;

#[derive(Clone, Copy)]
pub struct SpriteMeta {
    pub width: u16,
    pub height: u16,
    pub pal_count: u16,
    pub data_offset: u32,
    pub rle_len: u32,
}

#[derive(Clone, Copy)]
pub struct SpritePack<'a> {
    data: &'a [u8],
    count: usize,
}

impl<'a> SpritePack<'a> {
    pub fn new(data: &'a [u8]) -> Option<Self> {
        if data.len() < 12 || &data[..6] != b"EEVP\x01\x00" {
            return None;
        }
        let count = u16::from_le_bytes([data[6], data[7]]) as usize;
        let header_end = 12 + count * 16;
        if data.len() < header_end {
            return None;
        }
        let pack = Self { data, count };
        for id in 0..count {
            let meta = pack.meta(id)?;
            if meta.width == 0
                || meta.height == 0
                || !(1..=256).contains(&meta.pal_count)
                || (meta.data_offset as usize) < header_end
            {
                return None;
            }
            let mut remaining = usize::from(meta.width) * usize::from(meta.height);
            let encoded = pack.rle_bytes(&meta);
            if encoded.len() % 2 != 0 {
                return None;
            }
            for run in encoded.chunks_exact(2) {
                if run[0] == 0 || u16::from(run[1]) >= meta.pal_count {
                    return None;
                }
                remaining = remaining.checked_sub(usize::from(run[0]))?;
            }
            if remaining != 0 {
                return None;
            }
        }
        Some(pack)
    }

    pub fn meta(&self, id: usize) -> Option<SpriteMeta> {
        if id >= self.count {
            return None;
        }
        let o = 12 + id * 16;
        let width = u16::from_le_bytes([self.data[o], self.data[o + 1]]);
        let height = u16::from_le_bytes([self.data[o + 2], self.data[o + 3]]);
        let pal_count = u16::from_le_bytes([self.data[o + 4], self.data[o + 5]]);
        let data_offset = u32::from_le_bytes([
            self.data[o + 8],
            self.data[o + 9],
            self.data[o + 10],
            self.data[o + 11],
        ]);
        let rle_len = u32::from_le_bytes([
            self.data[o + 12],
            self.data[o + 13],
            self.data[o + 14],
            self.data[o + 15],
        ]);
        Some(SpriteMeta {
            width,
            height,
            pal_count,
            data_offset,
            rle_len,
        })
    }

    pub fn palette_color(&self, m: &SpriteMeta, idx: u8) -> u32 {
        let i = idx as usize;
        if i >= m.pal_count as usize {
            return 0;
        }
        let o = m.data_offset as usize + i * 4;
        if o + 4 > self.data.len() {
            return 0;
        }
        u32::from_le_bytes([
            self.data[o],
            self.data[o + 1],
            self.data[o + 2],
            self.data[o + 3],
        ])
    }

    pub fn rle_bytes(&self, m: &SpriteMeta) -> &'a [u8] {
        let start = (m.data_offset as usize).saturating_add(usize::from(m.pal_count) * 4);
        let end = start.saturating_add(m.rle_len as usize);
        self.data.get(start..end).unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::DEFAULT_PACK;

    #[test]
    fn rejects_truncation_and_out_of_bounds_sprite_data() {
        assert!(SpritePack::new(DEFAULT_PACK).is_some());
        assert!(SpritePack::new(&DEFAULT_PACK[..DEFAULT_PACK.len() - 1]).is_none());
        let mut invalid = [0; DEFAULT_PACK.len()];
        invalid.copy_from_slice(DEFAULT_PACK);
        invalid[20..24].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(SpritePack::new(&invalid).is_none());
    }
}
