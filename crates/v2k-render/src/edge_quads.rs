//! The `0x22` model-edge ribbon corners (`FUN_00459000` near, `FUN_00459550`
//! fogged), shared by both renderers. The constructors that queue them, and
//! the `0x02` hairlines of `FUN_00458C60`, are in `software/model.rs`.

/// Whether a ribbon whose points leave the 16-bit screen range is dropped
/// (`PortFixes::far_ribbons`) or wraps across the screen as retail draws it.
static DROP_WRAPPED_RIBBONS: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(true);

/// Set once from the run's port fixes.
pub fn set_drop_wrapped_ribbons(drop: bool) {
    DROP_WRAPPED_RIBBONS.store(drop, std::sync::atomic::Ordering::Relaxed);
}

pub(crate) fn drop_wrapped_ribbons() -> bool {
    DROP_WRAPPED_RIBBONS.load(std::sync::atomic::Ordering::Relaxed)
}

/// The quad of `FUN_00459000` / `FUN_00459550`, shared by both renderers:
/// corners at the first point, the second, the second and the first, the first
/// two on the same side. All arithmetic is retail's: 16-bit deltas, a 16-bit
/// length and Q15 direction, and corner stores that wrap. `sprite` is the
/// record's width and height. With `drop_wrapped`, a quad whose delta, length
/// or corner would not survive the truncation is dropped instead. `None` also
/// where retail divides by zero.
pub(crate) fn ribbon_corners(
    a: [i16; 2],
    b: [i16; 2],
    half: (i16, i16),
    sprite: (u32, u32),
    drop_wrapped: bool,
) -> Option<[[i16; 2]; 4]> {
    // A value retail truncates to 16 bits, or nothing if the fix is on and
    // the truncation would change it.
    let narrow = |value: i32| {
        if drop_wrapped {
            i16::try_from(value).ok()
        } else {
            Some(value as i16)
        }
    };
    let delta = |from: i16, to: i16| narrow(i32::from(to) - i32::from(from)).map(i32::from);
    let (dx, dy) = (delta(a[0], b[0])?, delta(a[1], b[1])?);
    let root = v2k_formats::fixed_math::retail_integer_sqrt(
        dx.wrapping_mul(dx).wrapping_add(dy.wrapping_mul(dy)),
    );
    let length = i32::from(narrow((root as i32).wrapping_add(1))?);
    let direction = |d: i32| (d << 15).checked_div(length).map(|u| i32::from(u as i16));
    let (ux, uy) = (direction(dx)?, direction(dy)?);
    let (width, height) = sprite;
    let reach = (height.wrapping_mul(length as u32) as i32)
        .checked_div(width.wrapping_sub(height).wrapping_mul(2) as i32)?;
    let ex = reach.wrapping_mul(ux) >> 15;
    let ey = reach.wrapping_mul(uy) >> 15;
    let mut px = -((i32::from(half.0) * uy) >> 15);
    let mut py = (i32::from(half.1) * ux) >> 15;
    if px as i16 == 0 {
        px = 1;
    }
    if py as i16 == 0 {
        py = 1;
    }
    let corner = |point: [i16; 2], side: i32, end: i32| {
        let x = i32::from(point[0])
            .wrapping_add(side * px)
            .wrapping_add(end.wrapping_mul(ex));
        let y = i32::from(point[1])
            .wrapping_add(side * py)
            .wrapping_add(end.wrapping_mul(ey));
        Some([narrow(x)?, narrow(y)?])
    };
    Some([
        corner(a, 1, -1)?,
        corner(b, 1, 1)?,
        corner(b, -1, 1)?,
        corner(a, -1, -1)?,
    ])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_far_ribbon_wraps_like_retail_unless_the_fix_drops_it() {
        let (a, b) = ([-30000_i16, 0], [30000_i16, 0]);
        // Retail's 16-bit delta is 60000 - 65536, so the ribbon points the
        // other way and its tips stay on the 16-bit screen.
        let wrapped = ribbon_corners(a, b, (4, 4), (12, 4), false).unwrap();
        assert!(wrapped[0][0] > a[0], "{wrapped:?}");
        assert!(ribbon_corners(a, b, (4, 4), (12, 4), true).is_none());
    }
}
