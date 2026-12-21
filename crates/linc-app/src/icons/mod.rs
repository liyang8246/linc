#[rustfmt::skip]
pub(crate) mod lucide;

use crate::theme;
use cpui::{Bitmap, Color};

pub(crate) fn rasterize(path: &str, color: Color, size: u32) -> Bitmap {
    use zeno::{Cap, Join, Mask, Stroke, Transform};
    let side = size * 3;
    let scale = side as f32 / 24.;
    let width = if path == lucide::DOT { 9.6 } else { 1.7 };
    let (mask, _) = Mask::new(path)
        .size(side, side)
        .transform(Some(Transform::scale(scale, scale)))
        .style(Stroke::new(width).join(Join::Round).cap(Cap::Round))
        .render();
    let [r, g, b] = theme::rgb8(color);
    let rgba: Vec<_> = mask.into_iter().flat_map(|a| [r, g, b, a]).collect();
    Bitmap::from_rgba(side, side, rgba).expect("one RGBA pixel per Lucide mask sample")
}

macro_rules! icon {
    ($name:ident) => {
        lucide!($name, $crate::theme::TEXT_MUTED)
    };
    ($name:ident, $color:expr) => {
        lucide!($name, $color, 16)
    };
    ($name:ident, $color:expr, $size:expr) => {{
        static ICON: std::sync::LazyLock<cpui::Bitmap> = std::sync::LazyLock::new(|| {
            $crate::icons::rasterize($crate::icons::lucide::$name, $color, $size)
        });
        &*ICON
    }};
}

pub(crate) use icon as lucide;

pub(crate) fn signal_icon(level: u64) -> &'static Bitmap {
    match level {
        4 => lucide!(SIGNAL, theme::SUCCESS),
        3 => lucide!(SIGNAL_HIGH, theme::WARNING),
        2 => lucide!(SIGNAL_MEDIUM, theme::WARNING),
        1 => lucide!(SIGNAL_LOW, theme::DANGER),
        _ => lucide!(SIGNAL_ZERO, theme::DANGER),
    }
}
