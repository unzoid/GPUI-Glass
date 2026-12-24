//! What lies on other things or moves them: text fields, words on glass, trays, motion and symbols.

use crate::buttons::{page, row, rows};
use crate::page;
use gpui::{Context, Entity, FontWeight, IntoElement, Render, SharedString, Window, div, prelude::*, px};
use uiui::colors::DynamicColor;
use uiui::flow::flow;
use uiui::letters::morph;
use uiui::mark::Mark;
use uiui::text::TextStyle;
use uiui::{
    GlassButton, GlassButtonEvent, GlassPanel, GlassTabs, PresentationHost, Symbol, TextField, TextFieldStyle, Theme,
    Tray, ValueChanged,
};

pub struct Fields {
    glass: Entity<TextField>,
    on_panel: Entity<TextField>,
    panel: GlassPanel,
    plain: [Entity<TextField>; 2],
}

impl Fields {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let glass =
            cx.new(|cx| TextField::new("Search", cx).style(TextFieldStyle::Glass).symbol(Symbol::MAGNIFYING_GLASS));
        let on_panel = cx.new(|cx| TextField::new("On a glass panel", cx).style(TextFieldStyle::Bare));
        let name = cx.new(|cx| TextField::new("Name", cx));
        let secret = cx.new(|cx| TextField::new("Password", cx).secret());
        name.update(cx, |field, cx| field.set_text("Lighthouse", cx));
        secret.update(cx, |field, cx| field.set_text("lighthouse", cx));
        Self { glass, on_panel, panel: GlassPanel::rounded(20.0), plain: [name, secret] }
    }
}

impl Render for Fields {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let on_panel =
            div().relative().w(px(320.0)).p(px(16.0)).child(self.panel.element()).child(self.on_panel.clone());
        let plain = div()
            .relative()
            .w(px(380.0))
            .p(px(20.0))
            .flex()
            .flex_col()
            .gap(px(14.0))
            .child(page::card(DynamicColor::SECONDARY_SYSTEM_GROUPED_BACKGROUND, 1.0, 26.0, cx))
            .children(self.plain.clone());
        page(0, cx).child(
            rows()
                .child(row("Glass", div().w(px(320.0)).child(self.glass.clone())))
                .child(row("Bare, on a panel of glass", on_panel))
                .child(row("Plain, and one that hides what is typed", plain)),
        )
    }
}

pub struct GlassWords {
    capsule: Entity<GlassTabs>,
    bare: Entity<GlassTabs>,
}

const PLACES: [&str; 5] = ["Home", "Movies", "Shows", "Music", "Library"];

impl GlassWords {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let capsule = cx.new(|cx| GlassTabs::new(PLACES, Some(1), cx));
        let bare = cx.new(|cx| {
            let mut tabs = GlassTabs::new(PLACES, Some(0), cx);
            tabs.set_bare(true, cx);
            tabs
        });
        cx.subscribe(&capsule, |_, _, _: &ValueChanged<usize>, cx| cx.notify()).detach();
        Self { capsule, bare }
    }
}

impl Render for GlassWords {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let chosen = self.capsule.read(cx).chosen().map_or("nothing", |index| PLACES[index]);
        page(2, cx).child(
            rows()
                .child(row("On glass", self.capsule.clone()))
                .child(row("Without the capsule", self.bare.clone()))
                .child(SharedString::from(format!("Shows {chosen}"))),
        )
    }
}

/// What is on the tray. Its second step is higher, and the tray follows.
struct Steps {
    is_second: bool,
    next: Entity<GlassButton>,
    back: Entity<GlassButton>,
}

impl Steps {
    fn new(host: Entity<PresentationHost>, cx: &mut Context<Self>) -> Self {
        let next = cx.new(|cx| GlassButton::title("Continue", cx).prominent());
        let back = cx.new(|cx| GlassButton::title("Back", cx));
        cx.subscribe(&next, move |steps: &mut Self, next, _: &GlassButtonEvent, cx| {
            if steps.is_second {
                host.update(cx, |host, cx| host.dismiss(cx));
                return;
            }
            steps.is_second = true;
            next.update(cx, |next, cx| next.set_title("Done", cx));
            cx.notify();
        })
        .detach();
        cx.subscribe(&back, |steps, _, _: &GlassButtonEvent, cx| steps.restart(cx)).detach();
        Self { is_second: false, next, back }
    }

    fn restart(&mut self, cx: &mut Context<Self>) {
        self.is_second = false;
        self.next.update(cx, |next, cx| next.set_title("Continue", cx));
        cx.notify();
    }
}

impl Render for Steps {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (title, about, key) = if self.is_second {
            let about = "The tray takes the height of what is on it. It is as high as this step needs, and the button \
                         below only changes its word.";
            ("One Step Later", about, "second")
        } else {
            ("A Short Flow", "A tray grows out of its button and goes back into it.", "first")
        };
        let words = div()
            .flex()
            .flex_col()
            .gap(px(8.0))
            .child(div().text_size(px(22.0)).line_height(px(28.0)).font_weight(FontWeight::BOLD).child(title))
            .child(div().text_color(page::color(DynamicColor::SECONDARY_LABEL, cx)).child(about));
        div().p(px(24.0)).flex().flex_col().gap(px(20.0)).child(flow("step").w_full().item(key, words)).child(
            div()
                .flex()
                .justify_end()
                .gap(px(10.0))
                .when(self.is_second, |line| line.child(self.back.clone()))
                .child(self.next.clone()),
        )
    }
}

pub struct Trays {
    open: Entity<GlassButton>,
}

impl Trays {
    pub fn new(host: Entity<PresentationHost>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let steps = cx.new(|cx| Steps::new(host.clone(), cx));
        let open = cx.new(|cx| GlassButton::title("Open the Tray", cx));
        cx.subscribe_in(&open, window, move |_, open, _: &GlassButtonEvent, window, cx| {
            steps.update(cx, |steps, cx| steps.restart(cx));
            let tray = Tray::new(steps.clone(), "A short flow", px(380.0));
            host.update(cx, |host, cx| host.present_tray(tray, Some(open.clone()), window, cx));
        })
        .detach();
        Self { open }
    }
}

impl Render for Trays {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        page(1, cx).child(rows().pt(px(page::TOP + 190.0)).child(self.open.clone()))
    }
}

pub struct Motion {
    count: usize,
    order: Vec<&'static str>,
    chosen: usize,
    mark: Mark,
    buttons: [Entity<GlassButton>; 3],
}

const SPANS: [&str; 4] = ["Yesterday", "Today", "This Week", "All"];

impl Motion {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let buttons = ["Add", "Remove", "Turn Around"].map(|name| cx.new(|cx| GlassButton::title(name, cx)));
        for (index, button) in buttons.iter().enumerate() {
            cx.subscribe(button, move |page, _, _: &GlassButtonEvent, cx| {
                match index {
                    0 => {
                        let missing = ["Lighthouse", "Old Harbour", "Dune Path", "Glass Works"];
                        page.order.extend(missing.into_iter().find(|name| !page.order.contains(name)));
                    }
                    1 => drop(page.order.pop()),
                    _ => page.order.reverse(),
                }
                page.count += 7;
                cx.notify();
            })
            .detach();
        }
        let order = vec!["Lighthouse", "Old Harbour", "Dune Path"];
        Self { count: 1_284, order, chosen: 1, mark: Mark::default(), buttons }
    }
}

impl Render for Motion {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let fill = page::color(DynamicColor::SECONDARY_SYSTEM_FILL, cx);
        let ground = self.mark.view(move |place, light, window, _| {
            window.paint_quad(gpui::fill(place, fill.opacity(light)).corner_radii(px(17.0)));
        });
        let spans = SPANS.iter().enumerate().map(|(index, name)| {
            div()
                .id(*name)
                .relative()
                .px(px(14.0))
                .py(px(6.0))
                .when(index == self.chosen, |span| span.child(self.mark.place()))
                .on_click(cx.listener(move |page, _, _, cx| {
                    page.chosen = index;
                    cx.notify();
                }))
                .child(*name)
        });
        let items = self.order.iter().map(|name| {
            let line = div()
                .relative()
                .w(px(300.0))
                .h(px(44.0))
                .px(px(16.0))
                .flex()
                .items_center()
                .child(page::card(DynamicColor::SECONDARY_SYSTEM_BACKGROUND, 1.0, 14.0, cx))
                .child(*name);
            (*name, line)
        });
        let count = format!("{} visits", self.count);
        div().size_full().child(
            rows()
                .child(row(
                    "Letters that change into others",
                    div().child(morph("count", count).style(TextStyle::new(34.0, 41.0)).centered()),
                ))
                .child(row(
                    "A mark that glides to what is chosen",
                    div().relative().flex().gap(px(4.0)).child(ground).children(spans),
                ))
                .child(row("A list whose lines come, go and change places", flow("list").gap(px(8.0)).items(items)))
                .child(div().flex().gap(px(12.0)).children(self.buttons.clone())),
        )
    }
}

pub struct Symbols;

impl Render for Symbols {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (tint, faint) = (cx.global::<Theme>().tint, page::color(DynamicColor::SECONDARY_LABEL, cx));
        let tiles = Symbol::ALL.iter().map(|(name, symbol)| {
            div()
                .w(px(96.0))
                .h(px(78.0))
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap(px(8.0))
                .child(symbol.icon(24.0, tint))
                .child(
                    div()
                        .text_size(px(10.0))
                        .line_height(px(13.0))
                        .text_color(faint)
                        .child(name.to_lowercase().replace('_', " ")),
                )
        });
        page::scrolls("symbols").child(div().flex().flex_wrap().justify_center().children(tiles))
    }
}
