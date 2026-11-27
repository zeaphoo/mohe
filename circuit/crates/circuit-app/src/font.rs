//! Embedded CJK font support.
//!
//! The previous approach (egui-chinese-font) read font files from the
//! filesystem at runtime, which does not exist in the browser. Instead we
//! embed a subset of Noto Sans CJK SC (SIL OFL 1.1, see
//! `assets/fonts/OFL.txt`) compiled into the binary, so both the native app
//! and the wasm build get Chinese glyphs with zero runtime I/O.
//!
//! The subset covers the CJK Unified Ideographs block (U+4E00-U+9FFF), CJK
//! punctuation, fullwidth forms, plus the exact glyphs used by
//! `assets/locale_zh.txt`, so arbitrary user-typed Chinese also renders.

use egui::{FontData, FontDefinitions, FontFamily};

/// Subsetted Noto Sans CJK SC (OFL-1.1), generated from the system
/// `NotoSansCJK-Regular.ttc` (font index 2) with pyftsubset.
pub static CJK_FONT: &[u8] = include_bytes!("../../../assets/fonts/NotoSansSC-subset.otf");

/// Install the embedded CJK font as the last fallback for both the
/// proportional and monospace families. Latin/ASCII still renders with
/// egui's built-in fonts; CJK glyphs come from the embedded subset.
pub fn install_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    fonts
        .font_data
        .insert("noto-cjk".to_owned(), FontData::from_static(CJK_FONT).into());
    for family in [FontFamily::Proportional, FontFamily::Monospace] {
        fonts
            .families
            .entry(family)
            .or_default()
            .push("noto-cjk".to_owned());
    }
    ctx.set_fonts(fonts);
}
