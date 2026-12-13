use crate::pack::SpritePack;

pub fn clear(fb: &mut [u32], color: u32) {
    for px in fb.iter_mut() {
        *px = color;
    }
}

pub(crate) fn draw_text(
    fb: &mut [u32],
    w: usize,
    h: usize,
    x: i32,
    y: i32,
    text: &[u8],
    color: u32,
) {
    let left = x - (text.len() as i32 * 12 - 2) / 2;
    for (index, letter) in text.iter().enumerate() {
        let rows: [u8; 7] = match letter {
            b'A' => [14, 17, 17, 31, 17, 17, 17],
            b'C' => [14, 17, 16, 16, 16, 17, 14],
            b'D' => [28, 18, 17, 17, 17, 18, 28],
            b'H' => [17, 17, 17, 31, 17, 17, 17],
            b'I' => [14, 4, 4, 4, 4, 4, 14],
            b'L' => [16, 16, 16, 16, 16, 16, 31],
            b'N' => [17, 25, 25, 21, 19, 19, 17],
            b'O' => [14, 17, 17, 17, 17, 17, 14],
            b'R' => [30, 17, 17, 30, 20, 18, 17],
            b'S' => [15, 16, 16, 14, 1, 1, 30],
            b'U' => [17, 17, 17, 17, 17, 17, 14],
            b'W' => [17, 17, 17, 21, 21, 27, 17],
            b'X' => [17, 17, 10, 4, 10, 17, 17],
            _ => continue,
        };
        for (row, bits) in rows.into_iter().enumerate() {
            for col in 0..5 {
                if bits & (16 >> col) != 0 {
                    draw_rect(
                        fb,
                        w,
                        h,
                        left + index as i32 * 12 + col * 2,
                        y + row as i32 * 2,
                        2,
                        2,
                        color,
                        255,
                    );
                }
            }
        }
    }
}

#[inline]
pub fn blend_pixel(fb: &mut [u32], w: usize, h: usize, x: i32, y: i32, rgb: u32, alpha: u8) {
    if x < 0 || y < 0 || x >= w as i32 || y >= h as i32 || alpha == 0 {
        return;
    }
    let idx = (y as usize) * w + (x as usize);
    if alpha == 255 {
        fb[idx] = rgb;
        return;
    }
    let dst = fb[idx];
    let a = alpha as u32;
    let ia = 255 - a;
    let sr = (rgb >> 16) & 0xff;
    let sg = (rgb >> 8) & 0xff;
    let sb = rgb & 0xff;
    let dr = (dst >> 16) & 0xff;
    let dg = (dst >> 8) & 0xff;
    let db = dst & 0xff;
    let r = (sr * a + dr * ia) / 255;
    let g = (sg * a + dg * ia) / 255;
    let b = (sb * a + db * ia) / 255;
    fb[idx] = (r << 16) | (g << 8) | b;
}

pub fn draw_rect(
    fb: &mut [u32],
    w: usize,
    h: usize,
    x: i32,
    y: i32,
    rw: i32,
    rh: i32,
    rgb: u32,
    alpha: u8,
) {
    for dy in 0..rh {
        for dx in 0..rw {
            blend_pixel(fb, w, h, x + dx, y + dy, rgb, alpha);
        }
    }
}

pub fn draw_radial_glow(
    fb: &mut [u32],
    w: usize,
    h: usize,
    cx: i32,
    cy: i32,
    radius: i32,
    rgb: u32,
    max_alpha: u8,
) {
    if radius <= 1 || max_alpha == 0 {
        return;
    }
    let r2 = (radius as i64) * (radius as i64);
    let y0 = (cy - radius).max(0);
    let y1 = (cy + radius).min(h as i32 - 1);
    let x0 = (cx - radius).max(0);
    let x1 = (cx + radius).min(w as i32 - 1);
    for y in y0..=y1 {
        let dy = (y - cy) as i64;
        let dy2 = dy * dy;
        for x in x0..=x1 {
            let dx = (x - cx) as i64;
            let d2 = dx * dx + dy2;
            if d2 < r2 {
                let falloff = ((r2 - d2) * 255 / r2) as u32;
                let a = ((falloff * falloff * (max_alpha as u32)) / (255 * 255)) as u8;
                blend_pixel(fb, w, h, x, y, rgb, a);
            }
        }
    }
}

pub fn draw_sprite(
    fb: &mut [u32],
    w: usize,
    h: usize,
    pack: &SpritePack<'_>,
    id: usize,
    foot_x: i32,
    foot_y: i32,
    scale_fp: i32,
    flip_x: bool,
    white: bool,
    alpha: u8,
) {
    draw_sprite_on_grid(
        fb, w, h, pack, id, foot_x, foot_y, scale_fp, flip_x, white, alpha, None, 0,
    );
}

pub(crate) fn draw_stone(
    fb: &mut [u32],
    w: usize,
    h: usize,
    pack: &SpritePack<'_>,
    id: usize,
    foot_x: i32,
    foot_y: i32,
    alpha: u8,
) {
    draw_sprite_on_grid(
        fb,
        w,
        h,
        pack,
        id,
        foot_x,
        foot_y,
        3 * 256,
        false,
        false,
        alpha,
        Some((20, 20)),
        0,
    );
}

pub(crate) fn draw_jump_pose(
    fb: &mut [u32],
    w: usize,
    h: usize,
    pack: &SpritePack<'_>,
    id: usize,
    x: i32,
    y: i32,
    scale: i32,
    flip: bool,
    stretch: f32,
    lean: i32,
) {
    let Some(meta) = pack.meta(id) else { return };
    let width = (meta.width as f32 * (1.0 - stretch * 0.65) + 0.5) as i32;
    let height = (meta.height as f32 * (1.0 + stretch) + 0.5) as i32;
    let lean = if flip { lean } else { -lean };
    draw_sprite_on_grid(
        fb,
        w,
        h,
        pack,
        id,
        x,
        y,
        scale,
        flip,
        false,
        255,
        Some((width, height)),
        lean,
    );
}

fn grid_edge(edge: i32, source_len: i32, grid_len: i32) -> i32 {
    if source_len == grid_len {
        edge
    } else {
        ((2 * edge as i64 * grid_len as i64 + source_len as i64 - 1) / (2 * source_len as i64))
            as i32
    }
}

fn draw_sprite_on_grid(
    fb: &mut [u32],
    w: usize,
    h: usize,
    pack: &SpritePack<'_>,
    id: usize,
    foot_x: i32,
    foot_y: i32,
    scale_fp: i32,
    flip_x: bool,
    white: bool,
    alpha: u8,
    grid: Option<(i32, i32)>,
    lean: i32,
) {
    let Some(m) = pack.meta(id) else {
        return;
    };
    if scale_fp <= 0 || alpha == 0 {
        return;
    }
    let sw = m.width as i32;
    let sh = m.height as i32;
    let (gw, gh) = grid.unwrap_or((sw, sh));
    let dw = (gw * scale_fp) >> 8;
    let dh = (gh * scale_fp) >> 8;
    let ox = foot_x - dw / 2;
    let oy = foot_y - dh;
    let minimum = i32::from(grid.is_none());

    let rle = pack.rle_bytes(&m);
    let mut px_i: i32 = 0;
    let mut k = 0usize;
    while k + 1 < rle.len() {
        let count = rle[k] as i32;
        let col_idx = rle[k + 1];
        k += 2;
        if col_idx == 0 {
            px_i += count;
            continue;
        }
        let rgb = if white {
            0x00ff_ffff
        } else {
            pack.palette_color(&m, col_idx)
        };
        for _ in 0..count {
            let sx = px_i % sw;
            let sy = px_i / sw;
            px_i += 1;
            let msx = if flip_x { sw - 1 - sx } else { sx };
            let row_x = ox + lean * (sh - 1 - sy) / sh;
            let x0 = row_x + ((grid_edge(msx, sw, gw) * scale_fp) >> 8);
            let x1 = row_x + ((grid_edge(msx + 1, sw, gw) * scale_fp) >> 8);
            let y0 = oy + ((grid_edge(sy, sh, gh) * scale_fp) >> 8);
            let y1 = oy + ((grid_edge(sy + 1, sh, gh) * scale_fp) >> 8);
            for dy in y0..y1.max(y0 + minimum) {
                for dx in x0..x1.max(x0 + minimum) {
                    blend_pixel(fb, w, h, dx, dy, rgb, alpha);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        pack::{SPRITE_AMBER_CRYSTAL, SPRITE_CYAN_CRYSTAL},
        DEFAULT_PACK,
    };

    #[test]
    fn stones_fill_the_same_60_pixel_bounds_on_an_integer_grid() {
        let pack = SpritePack::new(DEFAULT_PACK).unwrap();
        for id in [SPRITE_AMBER_CRYSTAL, SPRITE_CYAN_CRYSTAL] {
            let mut buffer = [0; 60 * 60];
            draw_stone(&mut buffer, 60, 60, &pack, id, 30, 60, 255);
            for edge in [
                buffer[..60].iter().any(|&p| p != 0),
                buffer[59 * 60..].iter().any(|&p| p != 0),
                buffer.chunks_exact(60).any(|row| row[0] != 0),
                buffer.chunks_exact(60).any(|row| row[59] != 0),
            ] {
                assert!(edge, "sprite {id} has narrower bounds");
            }
            for y in 0..60 {
                for x in 0..60 {
                    assert_eq!(buffer[y * 60 + x], buffer[(y / 3 * 3) * 60 + x / 3 * 3]);
                }
            }
        }
    }
}
