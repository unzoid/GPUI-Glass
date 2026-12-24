//! Popovers out of glass buttons, and at the pointer.

use crate::controls::percentage;
use crate::page;
use gpui::{Context, Entity, MouseButton, SharedString, Window, div, prelude::*, px, rgb, size};
use uiui::colors::DynamicColor;
use uiui::{
    GlassButton, GlassButtonEvent, GlassButtonSize, Popover, PopoverAlign, PopoverSide, PresentationHost, Select,
    Slider, Source, Switch, Symbol, ValueChanged,
};

/// What the popover holds. It changes the page behind it.
pub struct Format {
    size: Entity<Slider>,
    bold: Entity<Switch>,
    wide: Entity<Switch>,
}

impl Format {
    fn new(cx: &mut Context<Self>) -> Self {
        let size = cx.new(|cx| Slider::new(0.3, cx));
        let [bold, wide] = [false, true].map(|on| cx.new(|cx| Switch::new(on, cx)));
        size.update(cx, |slider, cx| slider.set_accessibility_label("Text size", cx));
        bold.update(cx, |switch, cx| switch.set_accessibility_label("Bold text", cx));
        wide.update(cx, |switch, cx| switch.set_accessibility_label("Wide lines", cx));
        cx.subscribe(&size, |_, _, _: &ValueChanged<f64>, cx| cx.notify()).detach();
        for switch in [&bold, &wide] {
            cx.subscribe(switch, |_, _, _: &ValueChanged<bool>, cx| cx.notify()).detach();
        }
        Self { size, bold, wide }
    }
}

impl Render for Format {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let row = || div().flex().items_center().justify_between();
        div()
            .size_full()
            .px(px(24.0))
            .py(px(20.0))
            .flex()
            .flex_col()
            .justify_between()
            .child(
                row()
                    .child("Text Size")
                    .child(percentage(self.size.read(cx).value(), crate::appearance(cx)).text_size(px(15.0))),
            )
            .child(self.size.clone())
            .child(row().child("Bold Text").child(self.bold.clone()))
            .child(row().child("Wide Lines").child(self.wide.clone()))
    }
}

const SIDES: [(&str, PopoverSide); 5] = [
    ("Auto", PopoverSide::Auto),
    ("Top", PopoverSide::Top),
    ("Bottom", PopoverSide::Bottom),
    ("Left", PopoverSide::Left),
    ("Right", PopoverSide::Right),
];
const ALIGNS: [(&str, PopoverAlign); 3] =
    [("Start", PopoverAlign::Start), ("Center", PopoverAlign::Center), ("End", PopoverAlign::End)];

/// Where the popover with these controls opens.
pub struct Placing {
    side: Entity<Select>,
    align: Entity<Select>,
    replaces: Entity<Switch>,
}

impl Placing {
    fn new(host: Entity<PresentationHost>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let side = cx.new(|cx| {
            let options = SIDES.map(|(name, _)| name);
            Select::new(host.clone(), "Side", options, window, cx).select("Bottom", cx).size(GlassButtonSize::Small, cx)
        });
        let align = cx.new(|cx| {
            let options = ALIGNS.map(|(name, _)| name);
            Select::new(host, "Align", options, window, cx).select("Center", cx).size(GlassButtonSize::Small, cx)
        });
        for select in [&side, &align] {
            cx.subscribe(select, |_, _, _: &ValueChanged<SharedString>, cx| cx.notify()).detach();
        }
        let replaces = cx.new(|cx| Switch::new(false, cx));
        replaces.update(cx, |switch, cx| switch.set_accessibility_label("Replace the button", cx));
        Self { side, align, replaces }
    }

    fn popover(this: &Entity<Self>, cx: &gpui::App) -> Popover {
        let popover = Popover::new(this.clone(), "Placement", size(px(300.0), px(176.0)));
        let placing = this.read(cx);
        let named = |select: &Entity<Select>, name: &str| select.read(cx).selected().is_some_and(|id| id == name);
        let side =
            SIDES.iter().find(|(name, _)| named(&placing.side, name)).map_or_else(Default::default, |side| side.1);
        let align =
            ALIGNS.iter().find(|(name, _)| named(&placing.align, name)).map_or_else(Default::default, |align| align.1);
        if placing.replaces.read(cx).is_on() { popover } else { popover.beside(side, align) }
    }
}

impl Render for Placing {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let row = |name: &'static str| div().h(px(44.0)).flex().items_center().justify_between().child(name);
        div()
            .size_full()
            .px(px(24.0))
            .py(px(22.0))
            .flex()
            .flex_col()
            .child(row("Side").child(self.side.clone()))
            .child(row("Align").child(self.align.clone()))
            .child(row("Replace Button").child(self.replaces.clone()))
    }
}

pub struct Popovers {
    host: Entity<PresentationHost>,
    format: Entity<Format>,
    buttons: [Entity<GlassButton>; 3],
    placing: Entity<Placing>,
    beside: Entity<GlassButton>,
}

impl Popovers {
    pub fn new(host: Entity<PresentationHost>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let format = cx.new(Format::new);
        cx.observe(&format, |_, _, cx| cx.notify()).detach();
        let buttons = [
            cx.new(|cx| GlassButton::title("Format", cx)),
            cx.new(|cx| GlassButton::symbol(Symbol::SLIDERS, "Format", cx)),
            cx.new(|cx| GlassButton::title("From Below", cx)),
        ];
        for button in &buttons {
            cx.subscribe_in(button, window, |page, button, event: &GlassButtonEvent, window, cx| {
                if *event == GlassButtonEvent::Pressed {
                    page.present(button.clone(), window, cx);
                }
            })
            .detach();
        }
        let placing = cx.new(|cx| Placing::new(host.clone(), window, cx));
        cx.observe(&placing, |page, placing, cx| {
            let popover = Placing::popover(&placing, cx);
            page.host.update(cx, |host, cx| host.update_popover(popover, cx));
        })
        .detach();
        let beside = cx.new(|cx| GlassButton::symbol(Symbol::SLIDERS, "Placement", cx));
        cx.subscribe_in(&beside, window, |page, button, _: &GlassButtonEvent, window, cx| {
            let (popover, button) = (Placing::popover(&page.placing, cx), button.clone());
            page.host.update(cx, |host, cx| host.present_popover(popover, button, window, cx));
        })
        .detach();
        Self { host, format, buttons, placing, beside }
    }

    fn present(&mut self, source: impl Into<Source>, window: &mut Window, cx: &mut Context<Self>) {
        let popover = Popover::new(self.format.clone(), "Format", size(px(280.0), px(208.0)));
        self.host.update(cx, |host, cx| host.present_popover(popover, source, window, cx));
    }
}

const TEXT: &str = "Glass takes the light of what lies behind it. Press a button and its glass becomes the \
    glass of the popover, or right-click the page to open one at the pointer. The controls in it change \
    this text while it is open.";

impl Render for Popovers {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let format = self.format.read(cx);
        let text = (15.0 + 15.0 * format.size.read(cx).value()) as f32;
        let (bold, wide) = (format.bold.read(cx).is_on(), format.wide.read(cx).is_on());
        let [title, symbol, below] = &self.buttons;
        div()
            .size_full()
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(|page, event: &gpui::MouseDownEvent, window, cx| page.present(event.position, window, cx)),
            )
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .pt(px(page::TOP + 16.0))
                    .px(px(page::MARGIN))
                    .flex()
                    .flex_col()
                    .gap(px(20.0))
                    .child(
                        div()
                            .when(!wide, |text| text.max_w(px(420.0)))
                            .text_size(px(text))
                            .line_height(px((text * 1.4).round()))
                            .when(bold, |view| view.font_weight(gpui::FontWeight::SEMIBOLD))
                            .child(TEXT),
                    )
                    .child(
                        div().flex().gap(px(16.0)).children(
                            [0x99ccfa, 0xf7c491, 0xa6dbc2]
                                .map(|color| div().h(px(180.0)).flex_1().rounded(px(20.0)).bg(rgb(color))),
                        ),
                    )
                    .child(
                        div()
                            .text_size(px(13.0))
                            .line_height(px(18.0))
                            .text_color(page::color(DynamicColor::SECONDARY_LABEL, cx))
                            .child("A popover is as large as it is told to be, and never larger than the window."),
                    ),
            )
            .child(div().absolute().top(px(32.0)).left(px(page::MARGIN)).child(title.clone()))
            .child(div().absolute().top(px(32.0)).right(px(page::MARGIN)).child(symbol.clone()))
            .child(div().absolute().bottom(px(32.0)).left(px(page::MARGIN)).child(below.clone()))
            .child(
                div().absolute().top(px(330.0)).left_0().right_0().flex().justify_center().child(self.beside.clone()),
            )
    }
}
