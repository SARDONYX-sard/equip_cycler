//! Look and fonts of the editor.

use imgui::{Context, FontConfig, FontGlyphRanges, FontSource};

/// `dark` (default), `light` or `classic`.
pub fn apply_color_style(ctx: &mut Context, name: &str) {
    let style = ctx.style_mut();
    match name {
        "light" => style.use_light_colors(),
        "classic" => style.use_classic_colors(),
        _ => style.use_dark_colors(),
    };
}

/// Latin + Latin Extended-A/B (European languages) + general punctuation.
const RANGES_LATIN_EXT: &[u32] = &[0x0020, 0x024F, 0x2000, 0x206F, 0];

/// Glyph ranges a translation needs, by language name (`sLanguage` values
/// and translation file names, lowercase).
pub fn glyph_ranges_for(language: &str) -> Vec<FontGlyphRanges> {
    let mut ranges = vec![FontGlyphRanges::from_slice(RANGES_LATIN_EXT)];
    match language {
        // `FontGlyphRanges::japanese()` only has ~3000 common kanji (JIS level 2
        // and item names show as "?"); the full CJK range covers kana too.
        "japanese" => ranges.push(FontGlyphRanges::chinese_full()),
        "chinese" | "chinese_simplified" | "chinese_traditional" => {
            ranges.push(FontGlyphRanges::chinese_full())
        }
        "korean" => ranges.push(FontGlyphRanges::korean()),
        "russian" | "ukrainian" | "cyrillic" => ranges.push(FontGlyphRanges::cyrillic()),
        "thai" => ranges.push(FontGlyphRanges::thai()),
        "vietnamese" => ranges.push(FontGlyphRanges::vietnamese()),
        _ => {}
    }
    ranges
}

/// A Windows font covering `language`, used when no font file is configured.
pub fn system_font_for(language: &str) -> Option<&'static str> {
    let candidates: &[&str] = match language {
        "japanese" => &[
            "C:\\Windows\\Fonts\\meiryo.ttc",
            "C:\\Windows\\Fonts\\YuGothM.ttc",
            "C:\\Windows\\Fonts\\msgothic.ttc",
        ],
        "chinese" | "chinese_simplified" => {
            &["C:\\Windows\\Fonts\\msyh.ttc", "C:\\Windows\\Fonts\\simhei.ttf"]
        }
        "chinese_traditional" => &["C:\\Windows\\Fonts\\msjh.ttc", "C:\\Windows\\Fonts\\msyh.ttc"],
        "korean" => &["C:\\Windows\\Fonts\\malgun.ttf", "C:\\Windows\\Fonts\\gulim.ttc"],
        "thai" => &["C:\\Windows\\Fonts\\tahoma.ttf"],
        "russian" | "ukrainian" | "polish" | "czech" | "vietnamese" => {
            &["C:\\Windows\\Fonts\\segoeui.ttf", "C:\\Windows\\Fonts\\arial.ttf"]
        }
        _ => &[],
    };
    candidates.iter().copied().find(|p| std::path::Path::new(p).exists())
}

/// Loads the editor font: `font_file` (or a system font for `language`), all
/// glyph ranges merged into one font; ImGui's default font as fallback.
///
/// Returns the path of the loaded font, if any.
pub fn load_font(ctx: &mut Context, font_file: &str, size: f32, language: &str) -> Option<String> {
    let path = if font_file.is_empty() {
        system_font_for(language).map(str::to_owned)
    } else {
        Some(font_file.to_owned())
    };
    let data = path.as_ref().and_then(|p| std::fs::read(p).ok());
    match data {
        Some(data) => {
            // The atlas keeps referencing the TTF data; it lives for the process.
            let data: &'static [u8] = Box::leak(data.into_boxed_slice());
            let sources: Vec<FontSource<'_>> = glyph_ranges_for(language)
                .into_iter()
                .map(|glyph_ranges| FontSource::TtfData {
                    data,
                    size_pixels: size,
                    config: Some(FontConfig { glyph_ranges, ..FontConfig::default() }),
                })
                .collect();
            ctx.fonts().add_font(&sources);
            path
        }
        None => {
            ctx.fonts().add_font(&[FontSource::DefaultFontData {
                config: Some(FontConfig { size_pixels: size, ..FontConfig::default() }),
            }]);
            None
        }
    }
}
