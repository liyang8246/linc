#[rustfmt::skip]
pub(crate) mod lucide;

use cpui::Bitmap;

pub(crate) fn rasterize(path: &str, rgb: u32, size: u32) -> Bitmap {
    use zeno::{Cap, Join, Mask, Stroke, Transform};
    let side = size * 3;
    let scale = side as f32 / 24.;
    let width = if path == lucide::DOT { 9.6 } else { 1.7 };
    let (mask, _) = Mask::new(path)
        .size(side, side)
        .transform(Some(Transform::scale(scale, scale)))
        .style(Stroke::new(width).join(Join::Round).cap(Cap::Round))
        .render();
    let [_, r, g, b] = rgb.to_be_bytes();
    let rgba: Vec<_> = mask.into_iter().flat_map(|a| [r, g, b, a]).collect();
    Bitmap::from_rgba(side, side, rgba).expect("one RGBA pixel per Lucide mask sample")
}

macro_rules! icon {
    ($name:ident) => {
        lucide!($name, 0x64748b)
    };
    ($name:ident, $rgb:expr) => {
        lucide!($name, $rgb, 16)
    };
    ($name:ident, $rgb:expr, $size:expr) => {{
        static ICON: std::sync::LazyLock<cpui::Bitmap> = std::sync::LazyLock::new(|| {
            $crate::icons::rasterize($crate::icons::lucide::$name, $rgb, $size)
        });
        &*ICON
    }};
}

pub(crate) use icon as lucide;

pub(crate) fn signal_icon(level: u64) -> &'static Bitmap {
    match level {
        4 => lucide!(SIGNAL, 0x059669),
        3 => lucide!(SIGNAL_HIGH, 0xeab308),
        2 => lucide!(SIGNAL_MEDIUM, 0xeab308),
        1 => lucide!(SIGNAL_LOW, 0xdc2626),
        _ => lucide!(SIGNAL_ZERO, 0xdc2626),
    }
}
