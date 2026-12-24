//! What the pages of the gallery look alike in.

use gpui::{App, FontWeight, SharedString, canvas, div, prelude::*, px};
use gpui::{Div, Stateful, transparent_black};
use uiui::colors::DynamicColor;
use uiui::geometry::Rect;
use uiui::layer::{CornerCurve, Layer};

/// Where the content of a page begins, below its title.
pub const TOP: f32 = 88.0;
pub const MARGIN: f32 = 20.0;
const ROW: f32 = 52.0;
const CARD_RADIUS: f32 = 26.0;
/// How wide the ring around what has the focus is. The room for it is always there.
pub const RING: f32 = 2.0;

pub fn color(color: DynamicColor, cx: &App) -> gpui::Hsla {
    color.hsla(super::appearance(cx))
}

/// The title of a page, in the middle of its top bar.
pub fn title(title: impl Into<SharedString>) -> gpui::Div {
    div()
        .absolute()
        .top(px(43.0))
        .w_full()
        .text_center()
        .text_size(px(17.0))
        .line_height(px(22.0))
        .font_weight(FontWeight::SEMIBOLD)
        .child(title.into())
}

/// Content that scrolls below the title.
pub fn scrolls(id: &'static str) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .absolute()
        .inset_0()
        .top(px(TOP))
        .px(px(MARGIN))
        .pb(px(40.0))
        .overflow_y_scroll()
        .text_size(px(17.0))
        .line_height(px(22.0))
}

/// Fills its parent with the continuous corners of UIKit, which GPUI's own rounded boxes don't have.
pub fn card(color: DynamicColor, opacity: f32, radius: f64, cx: &App) -> impl IntoElement + use<> {
    let color = color.resolve(super::appearance(cx)).with_alpha(opacity);
    canvas(
        |_, _, _| {},
        move |bounds, (), window, _| {
            let side = |side: gpui::Pixels| f64::from(f32::from(side));
            let layer = Layer::new();
            layer.set_frame(Rect::from_size(uiui::geometry::size(side(bounds.size.width), side(bounds.size.height))));
            layer.set_corner_radius(radius);
            layer.set_corner_curve(CornerCurve::Continuous);
            layer.set_background(color);
            uiui::paint(&layer, bounds.origin, bounds, window);
        },
    )
    .absolute()
    .inset_0()
}

/// Rows on a card with a heading above it and a note below it.
pub fn section(
    heading: impl Into<SharedString>,
    rows: impl IntoIterator<Item = Stateful<Div>>,
    note: Option<&'static str>,
    cx: &App,
) -> gpui::Div {
    let secondary = color(DynamicColor::SECONDARY_LABEL, cx);
    let separator = color(DynamicColor::SEPARATOR, cx);
    let (rows, tint): (Vec<_>, _) = (rows.into_iter().collect(), tint(cx));
    let last = rows.len().saturating_sub(1);
    div()
        .flex()
        .flex_col()
        .flex_none()
        .pb(px(if note.is_some() { 7.0 } else { 16.0 }))
        .child(
            div()
                .h(px(40.0))
                .pt(px(8.0))
                .pl(px(MARGIN))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(secondary)
                .child(heading.into()),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .rounded(px(CARD_RADIUS))
                .overflow_hidden()
                .relative()
                .child(card(DynamicColor::SECONDARY_SYSTEM_GROUPED_BACKGROUND, 1.0, CARD_RADIUS.into(), cx))
                .children(rows.into_iter().enumerate().map(|(index, row)| {
                    // GPUI does not cut a row off at the round corners of the card.
                    let corner = |outer: bool, inner: f32| px(if outer { CARD_RADIUS } else { inner });
                    let (first, last) = (index == 0, index == last);
                    let row =
                        row.rounded_t(corner(first, 0.0)).rounded_b(corner(last, 0.0)).focus_visible(move |style| {
                            style.border_color(tint).rounded_t(corner(first, 10.0)).rounded_b(corner(last, 10.0))
                        });
                    div().relative().child(row).when(index > 0, |view| {
                        view.child(
                            div().absolute().top(px(-1.0)).left(px(MARGIN)).right(px(MARGIN)).h(px(1.0)).bg(separator),
                        )
                    })
                })),
        )
        .children(note.map(|note| {
            div().pt(px(8.0)).px(px(MARGIN)).text_size(px(13.0)).line_height(px(18.0)).text_color(secondary).child(note)
        }))
}

/// A row of a [`section`] that does something.
pub fn row(id: impl Into<gpui::ElementId>, label: impl Into<SharedString>, cx: &App) -> Stateful<Div> {
    let label = label.into();
    let highlight = color(DynamicColor::TERTIARY_SYSTEM_FILL, cx);
    div()
        .id(id)
        .h(px(ROW))
        .px(px(MARGIN - RING))
        .border(px(RING))
        .border_color(transparent_black())
        .flex()
        .items_center()
        .role(gpui::Role::Button)
        .aria_label(label.clone())
        .tab_index(0)
        .active(move |style| style.bg(highlight))
        .text_color(tint(cx))
        .child(label)
}

pub fn tint(cx: &App) -> gpui::Hsla {
    color(cx.global::<uiui::Theme>().tint, cx)
}
