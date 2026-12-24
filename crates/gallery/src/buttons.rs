//! Buttons, and what is made of them: groups, a morph, segments and selects, on glass over hills.

use crate::page;
use crate::tabs::hills;
use gpui::{Context, Entity, FontWeight, IntoElement, Render, SharedString, Window, div, prelude::*, px};
use uiui::colors::DynamicColor;
use uiui::{
    GlassButton, GlassButtonEvent, GlassButtonGroup, GlassButtonSize, GlassMorph, PresentationHost, Segment,
    SegmentedControl, SegmentedControlStyle, Select, SelectOption, Symbol, ValueChanged,
};

const APPLE: Symbol = Symbol::new(
    "M12 7.4c-1.6-1.3-6.9-1.5-6.9 4.9 0 4.2 2.7 8.1 4.9 8.1.9 0 1.2-.5 2-.5s1.1.5 2 .5c2.2 0 4.9-3.9 4.9-8.1 0-6.4-5.3-6.2-6.9-4.9z\
     M12 7.2c0-1.9.9-3.2 2.6-3.9",
    "",
);
const BANANA: Symbol = Symbol::new(
    "M19.3 4.4c1.4 7.9-4.3 14.8-13.7 14.6-1.1 0-1.9-.5-1.9-1.2 0-.8.8-1 1.8-1.3 5.6-1.5 9.4-5.8 10.9-11.6.4-1.5 2.6-1.8 2.9-.5z",
    "",
);
const BLUEBERRY: Symbol =
    Symbol::new("M12 5.2a7.6 7.6 0 1 1 0 15.2 7.6 7.6 0 0 1 0-15.2zM9.4 5.6l1.3 2.2L12 6.2l1.3 1.6 1.3-2.2", "");
const GRAPES: Symbol = Symbol::new(
    "M8.4 8.2a2.3 2.3 0 1 1 0 4.6 2.3 2.3 0 0 1 0-4.6zM15.6 8.2a2.3 2.3 0 1 1 0 4.6 2.3 2.3 0 0 1 0-4.6z\
     M12 12.4a2.3 2.3 0 1 1 0 4.6 2.3 2.3 0 0 1 0-4.6zM12 17a1.9 1.9 0 1 1 0 3.8 1.9 1.9 0 0 1 0-3.8z\
     M12 9.8V4.2M12 5.6c1-1.5 2.4-2 4-1.8",
    "",
);
const LIBRARY: Symbol = Symbol::new("M5.2 4.6v14.8M9.4 4.6v14.8M13.2 5.4l5.2 13.8", "");

pub fn page(palette: usize, cx: &gpui::App) -> gpui::Div {
    div().size_full().child(hills(palette, cx)).text_color(page::color(DynamicColor::LABEL, cx))
}

pub fn rows() -> gpui::Div {
    div().absolute().inset_0().pt(px(page::TOP + 24.0)).flex().flex_col().items_center().gap(px(28.0))
}

pub fn row(caption: &'static str, content: impl IntoElement) -> gpui::Div {
    div()
        .flex()
        .flex_col()
        .items_center()
        .gap(px(12.0))
        .child(div().text_size(px(13.0)).line_height(px(18.0)).font_weight(FontWeight::SEMIBOLD).child(caption))
        .child(content)
}

pub struct Buttons {
    group: Entity<GlassButtonGroup>,
    sizes: [Entity<GlassButton>; 3],
    kinds: [Entity<GlassButton>; 3],
    presses: usize,
}

impl Buttons {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let cancel = cx.new(|cx| GlassButton::title("Cancel", cx));
        let save = cx.new(|cx| GlassButton::title("Save", cx));
        let plus = cx.new(|cx| GlassButton::symbol(Symbol::PLUS, "Add", cx));
        let sizes = [
            cx.new(|cx| GlassButton::title("Small", cx).size(GlassButtonSize::Small)),
            cx.new(|cx| GlassButton::title("Regular", cx)),
            cx.new(|cx| GlassButton::title("Large", cx).size(GlassButtonSize::Large)),
        ];
        let kinds = [
            cx.new(|cx| GlassButton::title("Continue", cx).prominent()),
            cx.new(|cx| GlassButton::title("Share", cx).with_symbol(Symbol::SHARE)),
            cx.new(|cx| GlassButton::title("Disabled", cx)),
        ];
        kinds[2].update(cx, |button, cx| button.set_enabled(false, cx));
        for button in [&cancel, &save, &plus].into_iter().chain(&sizes).chain(&kinds) {
            cx.subscribe(button, |page, _, _: &GlassButtonEvent, cx| {
                page.presses += 1;
                cx.notify();
            })
            .detach();
        }
        let group = cx.new(|cx| GlassButtonGroup::new(vec![cancel, save, plus], cx));
        Self { group, sizes, kinds, presses: 0 }
    }
}

impl Render for Buttons {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let line = || div().flex().items_center().gap(px(16.0));
        page(0, cx).child(
            rows()
                .child(row("A group melts together while one is pressed", self.group.clone()))
                .child(row("Sizes", line().children(self.sizes.iter().cloned())))
                .child(row("Prominent, with a symbol, disabled", line().children(self.kinds.iter().cloned())))
                .child(SharedString::from(format!("Pressed {} times", self.presses))),
        )
    }
}

pub struct Morph {
    morph: Entity<GlassMorph>,
    last: SharedString,
}

impl Morph {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let pieces = [
            ("Add", Symbol::PLUS),
            ("Home", Symbol::HOUSE_FILL),
            ("Library", LIBRARY),
            ("Profile", Symbol::PERSON_CIRCLE),
        ];
        let buttons: Vec<_> = pieces
            .map(|(name, symbol)| cx.new(|cx| GlassButton::symbol(symbol, name, cx).size(GlassButtonSize::Large)))
            .into();
        for (button, (name, _)) in buttons.iter().zip(pieces).skip(1) {
            cx.subscribe(button, move |page, _, _: &GlassButtonEvent, cx| {
                page.last = name.into();
                cx.notify();
            })
            .detach();
        }
        Self { morph: cx.new(|cx| GlassMorph::new(buttons, cx).turns(45.0)), last: "nothing yet".into() }
    }
}

impl Render for Morph {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        page(1, cx).child(
            rows()
                .pt(px(page::TOP + 150.0))
                .child(row("Press the plus", self.morph.clone()))
                .child(SharedString::from(format!("Chosen: {}", self.last))),
        )
    }
}

pub struct Segments {
    glass: Entity<SegmentedControl>,
    symbols: Entity<SegmentedControl>,
    plain: Entity<SegmentedControl>,
    disabled: Entity<SegmentedControl>,
}

const SPANS: [&str; 3] = ["Day", "Week", "Month"];

impl Segments {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let glass = cx.new(|cx| SegmentedControl::new(SPANS, 1, cx).style(SegmentedControlStyle::Glass));
        let symbols = [("Home", Symbol::HOUSE_FILL), ("Search", Symbol::MAGNIFYING_GLASS), ("Menu", Symbol::MENU)]
            .map(|(name, symbol)| Segment::new(name).symbol(symbol).hides_title());
        let symbols = cx.new(|cx| SegmentedControl::new(symbols, 0, cx).style(SegmentedControlStyle::Glass));
        let plain = cx.new(|cx| SegmentedControl::new(SPANS, 1, cx));
        let disabled = cx.new(|cx| {
            let segments = [Segment::new("On"), Segment::new("Off"), Segment::new("Unknown").disabled()];
            SegmentedControl::new(segments, 0, cx)
        });
        cx.subscribe(&glass, |_, _, _: &ValueChanged<usize>, cx| cx.notify()).detach();
        Self { glass, symbols, plain, disabled }
    }
}

impl Render for Segments {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let shown = self.glass.read(cx).selected_index();
        page(2, cx).child(
            rows()
                .child(row("Glass", self.glass.clone()))
                .child(row("Symbols", self.symbols.clone()))
                .child(
                    div()
                        .relative()
                        .w(px(380.0))
                        .p(px(20.0))
                        .flex()
                        .flex_col()
                        .gap(px(20.0))
                        .child(page::card(DynamicColor::SECONDARY_SYSTEM_GROUPED_BACKGROUND, 1.0, 26.0, cx))
                        .child(self.plain.clone())
                        .child(self.disabled.clone()),
                )
                .child(SharedString::from(format!("Shows a {}", SPANS[shown].to_lowercase()))),
        )
    }
}

pub struct Selects {
    fruit: Entity<Select>,
    quality: Entity<Select>,
}

impl Selects {
    pub fn new(host: Entity<PresentationHost>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let fruits = [
            SelectOption::new("apple", "Apple").symbol(APPLE),
            SelectOption::new("banana", "Banana").symbol(BANANA),
            SelectOption::new("blueberry", "Blueberry").symbol(BLUEBERRY).disabled(),
            SelectOption::new("grapes", "Grapes").symbol(GRAPES),
        ];
        let fruit = cx.new(|cx| Select::new(host.clone(), "Fruits", fruits, window, cx).select("apple", cx));
        let quality = cx.new(|cx| {
            Select::new(host, "Quality", ["Low", "Medium", "High"], window, cx).size(GlassButtonSize::Small, cx)
        });
        for select in [&fruit, &quality] {
            cx.subscribe(select, |_, _, _: &ValueChanged<SharedString>, cx| cx.notify()).detach();
        }
        Self { fruit, quality }
    }
}

impl Render for Selects {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let shown = |select: &Entity<Select>| select.read(cx).selected().cloned().unwrap_or("none".into());
        let text = format!("Fruit: {}, quality: {}", shown(&self.fruit), shown(&self.quality));
        page(1, cx).child(
            rows()
                .child(row("With symbols", self.fruit.clone()))
                .child(row("Small, with nothing chosen at first", self.quality.clone()))
                .child(SharedString::from(text)),
        )
    }
}
