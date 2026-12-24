//! The title bar the window draws itself, in the colours of the theme.

use crate::page;
use gpui::{App, Role, SharedString, Window, WindowControlArea, div, prelude::*, px, rgb, white};
use uiui::colors::DynamicColor;

/// How much of the top of the window it takes.
pub const HEIGHT: f32 = 32.0;
const WIDTH: f32 = 46.0;
const GLYPH: f32 = 10.0;

/// The font Windows draws its own buttons with. Windows 10 has an older one with the same glyphs.
pub fn icons(cx: &App) -> SharedString {
    let fonts = cx.text_system().all_font_names();
    let new = "Segoe Fluent Icons";
    if fonts.iter().any(|font| font == new) { new.into() } else { "Segoe MDL2 Assets".into() }
}

/// Lies above everything, so a window can be moved and closed whatever is open in it. Windows does what
/// the areas are for, which includes the layouts it shows over the button that maximizes.
pub fn title_bar(icons: SharedString, window: &Window, cx: &App) -> impl IntoElement + use<> {
    let glyphs = if window.is_window_active() { DynamicColor::LABEL } else { DynamicColor::SECONDARY_LABEL };
    let glyphs = page::color(glyphs, cx);
    let (label, hover, press) = (
        page::color(DynamicColor::LABEL, cx),
        page::color(DynamicColor::TERTIARY_SYSTEM_FILL, cx),
        page::color(DynamicColor::SYSTEM_FILL, cx),
    );
    let button = |area, name: &'static str, glyph: &'static str| {
        let closes = area == WindowControlArea::Close;
        // The red of Windows, which is the same in light and dark.
        let (hover, press, over) =
            if closes { (rgb(0xc42b1c).into(), rgb(0xb3271a).into(), white()) } else { (hover, press, label) };
        div()
            .id(name)
            .window_control_area(area)
            .role(Role::Button)
            .aria_label(name)
            .w(px(WIDTH))
            .h_full()
            .flex()
            .items_center()
            .justify_center()
            .hover(move |style| style.bg(hover).text_color(over))
            .active(move |style| style.bg(press).text_color(over))
            .child(glyph)
    };
    let (name, glyph) = if window.is_maximized() { ("Restore", "\u{e923}") } else { ("Maximize", "\u{e922}") };
    div()
        .absolute()
        .top_0()
        .left_0()
        .right_0()
        .h(px(HEIGHT))
        .flex()
        .font_family(icons)
        .text_size(px(GLYPH))
        .line_height(px(GLYPH))
        .text_color(glyphs)
        // Beside the buttons and not around them: the first area under the mouse counts.
        .child(div().id("title bar").window_control_area(WindowControlArea::Drag).flex_1().h_full())
        .child(button(WindowControlArea::Min, "Minimize", "\u{e921}"))
        .child(button(WindowControlArea::Max, name, glyph))
        .child(button(WindowControlArea::Close, "Close", "\u{e8bb}"))
}
