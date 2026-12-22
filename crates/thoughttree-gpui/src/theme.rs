use gpui::{px, rgb, App, Hsla};
use gpui_component::{Theme, ThemeMode};

pub fn bg() -> Hsla {
    rgb(0x04252c).into()
}
pub fn surface() -> Hsla {
    rgb(0x0a3038).into()
}
pub fn raised() -> Hsla {
    rgb(0x113b43).into()
}
pub fn border() -> Hsla {
    rgb(0x1a464e).into()
}
pub fn text() -> Hsla {
    rgb(0xe6f4ee).into()
}
pub fn muted() -> Hsla {
    rgb(0x9cbcb4).into()
}
pub fn accent() -> Hsla {
    rgb(0xc0facc).into()
}
pub fn danger() -> Hsla {
    rgb(0xf0857f).into()
}
pub fn edge() -> Hsla {
    rgb(0x4f7a76).into()
}
/// Lineage highlight, after the former TypeScript frontend: thicker edges 60%
/// of the way from `edge` to `accent` and a light accent tint on `surface`.
/// Every card border is already `accent`, so a soft accent glow marks the nodes.
pub fn lineage_edge() -> Hsla {
    rgb(0x93c7aa).into()
}
pub fn lineage_tint() -> Hsla {
    rgb(0x234c4d).into()
}
pub fn lineage_glow() -> Hsla {
    let mut glow: Hsla = accent();
    glow.a = 0.45;
    glow
}
/// Text selection: an accent tint. TextView paints it over the glyphs, so it
/// stays translucent; a stronger tint washes out the syntax colors in code.
pub fn selection() -> Hsla {
    accent().alpha(0.25)
}

pub fn init(cx: &mut App) {
    Theme::change(ThemeMode::Dark, None, cx);
    // `update`, unlike `global_mut`, carries the edits into the semantic
    // tokens and the text view defaults that tables and code blocks read.
    Theme::update(cx, |theme| {
        theme.background = bg();
        theme.foreground = text();
        theme.primary = accent();
        theme.primary_foreground = bg();
        theme.secondary = raised();
        theme.secondary_foreground = text();
        theme.muted = surface();
        theme.muted_foreground = muted();
        theme.popover = raised();
        theme.popover_foreground = text();
        theme.table_head = surface();
        theme.table_head_foreground = text();
        theme.border = border();
        theme.input = raised();
        theme.ring = accent();
        theme.selection = selection();
        theme.font_size = px(14.);
        theme.radius = px(6.);
    });
}

#[cfg(test)]
mod tests {
    use gpui::{Hsla, Rgba};
    use gpui_component::ActiveTheme;

    /// WCAG 2 contrast ratio of two opaque colors.
    fn contrast(a: Hsla, b: Hsla) -> f32 {
        fn luminance(color: Hsla) -> f32 {
            let linear = |channel: f32| {
                if channel <= 0.040_45 {
                    channel / 12.92
                } else {
                    ((channel + 0.055) / 1.055).powf(2.4)
                }
            };
            let Rgba { r, g, b, .. } = color.into();
            0.2126 * linear(r) + 0.7152 * linear(g) + 0.0722 * linear(b)
        }
        let (a, b) = (luminance(a), luminance(b));
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }

    #[gpui::test]
    fn palette_reaches_the_semantic_tokens_rich_text_reads(cx: &mut gpui::TestAppContext) {
        cx.update(|cx| {
            gpui_component::init(cx);
            super::init(cx);
            let theme = cx.theme();
            // Renderable tokens drift from the colors unless edits go through `update`.
            assert_eq!(theme.tokens.popover.color, super::raised());
            assert_eq!(theme.tokens.muted.color, super::surface());
            assert_eq!(theme.tokens.table_head.color, super::surface());
            assert_eq!(theme.tokens.table_head_foreground.color, super::text());
        });
    }

    #[gpui::test]
    fn selection_stands_out_and_keeps_text_readable(cx: &mut gpui::TestAppContext) {
        cx.update(|cx| {
            gpui_component::init(cx);
            super::init(cx);
            let theme = cx.theme();
            let (selection, text) = (theme.selection, theme.foreground);
            // The Panel and its code blocks, table heads, inline code, and text inputs.
            for background in [
                theme.background,
                theme.muted,
                theme.table_head,
                theme.accent,
                theme.input,
            ] {
                let highlight = background.blend(selection);
                let visible = contrast(highlight, background);
                assert!(visible >= 2., "highlight {visible} on {background:?}");
                // TextView paints a mouse selection over the glyphs; Select All
                // and text inputs paint it behind them.
                for glyphs in [text.blend(selection), text] {
                    let readable = contrast(glyphs, highlight);
                    assert!(readable >= 4.5, "text {readable} on {background:?}");
                }
            }
        });
    }
}
