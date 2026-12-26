//! A tab bar over a picture.

use crate::page;
use gpui::{
    Background, Bounds, Context, Entity, FontWeight, Pixels, Window, canvas, div, fill, linear_color_stop,
    linear_gradient, prelude::*, px, rgb,
};
use std::path::Path;
use std::rc::Rc;
use uiui::colors::DynamicColor;
use uiui::geometry::{Affine, point, rect};
use uiui::glass::Appearance;
use uiui::layer::{Contents, ImageData, Layer};
use uiui::{GlassButton, GlassButtonEvent, Symbol, TabBar, TabBarItem, ValueChanged};

const TABS: [(&str, Symbol); 3] =
    [("Home", Symbol::HOUSE_FILL), ("Search", Symbol::MAGNIFYING_GLASS), ("Profile", Symbol::PERSON_CIRCLE)];

/// The sky and the hills, from the back to the front.
const LIGHT: [[u32; 5]; 3] = [
    [0x8fd3f4, 0x4facc9, 0x2b7fa3, 0x1d5f86, 0x12405f],
    [0xffd9a0, 0xf7a072, 0xe5707e, 0xa3586d, 0x5c4a72],
    [0xd7f0c2, 0x9bd1a0, 0x5aa786, 0x36796f, 0x1f4e57],
];
const DARK: [[u32; 5]; 3] = [
    [0x0f2f45, 0x14506a, 0x103f58, 0x0c2c42, 0x081b2b],
    [0x40243d, 0x7a3b4e, 0x5c2f4a, 0x3c233f, 0x221730],
    [0x16332f, 0x28594d, 0x1d453f, 0x143230, 0x0c2022],
];

pub struct Tabs {
    bar: Entity<TabBar>,
    fold: Entity<GlassButton>,
    /// Shown in place of the hills, to compare the bar with UiUi's.
    wallpapers: Vec<Layer>,
    /// The bar stays above this.
    bottom: f32,
}

impl Tabs {
    pub fn new(wallpapers: Vec<Layer>, bottom: f32, cx: &mut Context<Self>) -> Self {
        let bar =
            cx.new(|cx| TabBar::new(TABS.map(|(title, symbol)| TabBarItem::new(title).symbol(symbol)).into(), 0, cx));
        cx.subscribe(&bar, |_, _, _: &ValueChanged<usize>, cx| cx.notify()).detach();
        let fold = cx.new(|cx| GlassButton::title("Minimize", cx));
        cx.subscribe(&fold, |page, _, _: &GlassButtonEvent, cx| {
            page.bar.update(cx, |bar, cx| bar.set_minimized(!bar.is_minimized(), true, cx));
        })
        .detach();
        // A click on the circle opens the bar too.
        cx.observe(&bar, |page, bar, cx| {
            let title = if bar.read(cx).is_minimized() { "Expand" } else { "Minimize" };
            page.fold.update(cx, |button, cx| button.set_title(title, cx));
        })
        .detach();
        Self { bar, fold, wallpapers, bottom }
    }
}

/// Reads the picture of every tab. `%` in `path` stands for the number of the tab.
pub fn pictures(path: &str) -> anyhow::Result<Vec<Layer>> {
    (0..TABS.len()).map(|tab| picture(Path::new(&path.replace('%', &tab.to_string())))).collect()
}

/// Reads a bitmap file as `--picture` writes it.
fn picture(path: &Path) -> anyhow::Result<Layer> {
    let file = std::fs::read(path)?;
    let number =
        |at: usize| file.get(at..at + 4).map(|bytes| i32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]));
    let (width, height) = number(18).zip(number(22)).unwrap_or_default();
    let (width, height) = (width.unsigned_abs(), height.unsigned_abs());
    let pixels = file.get(54..).unwrap_or_default().to_vec();
    anyhow::ensure!(width * height > 0 && pixels.len() == (4 * width * height) as usize, "not a 32 bit bitmap");
    let layer = Layer::new();
    layer.set_bounds(rect(0.0, 0.0, width.into(), height.into()));
    layer.set_anchor_point(point(0.0, 0.0));
    layer.set_contents(Contents::Image { data: Rc::new(ImageData::new(width, height, pixels)), tint: None });
    Ok(layer)
}

pub fn hills(palette: usize, cx: &gpui::App) -> impl IntoElement + use<> {
    let colors = if crate::appearance(cx) == Appearance::Dark { DARK } else { LIGHT }[palette];
    canvas(|_, _, _| {}, move |bounds, (), window, _| paint_hills(bounds, colors, window)).absolute().inset_0()
}

fn paint_hills(bounds: Bounds<Pixels>, colors: [u32; 5], window: &mut Window) {
    let fade = |top: u32, bottom: u32| -> Background {
        linear_gradient(180.0, linear_color_stop(rgb(top), 0.0), linear_color_stop(rgb(bottom), 1.0))
    };
    let (width, height) = (f32::from(bounds.size.width), f32::from(bounds.size.height));
    let at = |x: f32, y: f32| bounds.origin + gpui::point(px(x * width), px(y * height));
    window.paint_quad(fill(bounds, fade(colors[1], colors[0])));
    for (index, color) in colors.into_iter().enumerate().skip(1) {
        let depth = index as f32;
        let top = 0.2 + 0.16 * depth;
        let ridge = |x: f32| {
            top + 0.07 * (x * (5.0 + depth) + depth * 2.1).sin() + 0.025 * (x * (13.0 + 3.0 * depth) + depth).sin()
        };
        let mut hill = gpui::PathBuilder::fill();
        hill.move_to(at(0.0, 1.0));
        for step in 0..=96 {
            let x = step as f32 / 96.0;
            hill.line_to(at(x, ridge(x)));
        }
        hill.line_to(at(1.0, 1.0));
        hill.close();
        if let Ok(hill) = hill.build() {
            window.paint_path(hill, fade(color, colors[(index + 1).min(4)]));
        }
    }
}

impl Render for Tabs {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let selected = self.bar.read(cx).selected_index();
        let backdrop = match self.wallpapers.get(selected) {
            Some(picture) => {
                let picture = picture.clone();
                canvas(
                    |_, _, _| {},
                    move |bounds, (), window, _| {
                        let extent = picture.bounds().size;
                        let pixels = f64::from(f32::from(bounds.size.width)) / extent.width;
                        picture.set_transform(Affine::scale(pixels, pixels));
                        uiui::paint(&picture, bounds.origin, bounds, window);
                    },
                )
                .size_full()
                .into_any_element()
            }
            None => hills(selected, cx).into_any_element(),
        };
        let label = page::color(DynamicColor::LABEL, cx);
        div()
            .size_full()
            .child(div().absolute().inset_0().child(backdrop))
            .child(
                div()
                    .absolute()
                    .top(px(page::TOP + 18.0))
                    .left(px(24.0))
                    .right(px(24.0))
                    .max_w(px(520.0))
                    .h(px(158.0))
                    .child(page::card(DynamicColor::SECONDARY_SYSTEM_BACKGROUND, 0.82, 20.0, cx))
                    .px(px(20.0))
                    .pt(px(18.0))
                    .flex()
                    .flex_col()
                    .gap(px(6.0))
                    .text_color(label)
                    .child(
                        div().text_size(px(28.0)).line_height(px(37.0)).font_weight(FontWeight::BOLD).child("Tab Bar"),
                    )
                    .child(
                        div()
                            .text_size(px(15.0))
                            .line_height(px(20.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(format!("Selected: {}", TABS[selected].0)),
                    )
                    .child(
                        div()
                            .text_size(px(13.0))
                            .line_height(px(17.0))
                            .text_color(page::color(DynamicColor::SECONDARY_LABEL, cx))
                            .child("Click a tab, or hold and slide across the bar."),
                    ),
            )
            .child(
                div()
                    .absolute()
                    .bottom(px(self.bottom.max(20.0)))
                    .w_full()
                    .px(px(20.0))
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(24.0))
                    .child(self.fold.clone())
                    .child(self.bar.clone()),
            )
    }
}
