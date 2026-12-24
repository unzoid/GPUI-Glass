//! UiUi's navigation page, with a menu in its bar.

use crate::page;
use gpui::{Context, Entity, FontWeight, SharedString, Window, div, prelude::*, px, rgb};
use uiui::color::Color;
use uiui::colors::DynamicColor;
use uiui::{
    GlassButton, GlassButtonEvent, Menu, MenuItem, MenuLayout, MenuSection, PresentationHost, PresentationResult,
    Symbol,
};

const CARDS: [u32; 6] = [0x99ccfa, 0xbfabf2, 0xf7c491, 0xa6dbc2, 0xeba8ba, 0xbac9f7];

/// A menu of this page is open, and choices are meant for it.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Open {
    Options,
    Sort,
}

pub struct Menus {
    host: Entity<PresentationHost>,
    pub options: Entity<GlassButton>,
    pub next: Entity<GlassButton>,
    pub recents: Entity<GlassButton>,
    open: Option<Open>,
    favorite: bool,
    order: SharedString,
    sort: SharedString,
    depth: usize,
    pub last: Option<SharedString>,
}

fn item(id: &'static str) -> MenuItem {
    MenuItem::new(id, id)
}

impl Menus {
    pub fn new(host: Entity<PresentationHost>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let options = cx.new(|cx| GlassButton::symbol(Symbol::ELLIPSIS, "More", cx).opens_menu());
        let next = cx.new(|cx| GlassButton::title("Next", cx));
        let recents = cx.new(|cx| GlassButton::title("Recents", cx).opens_menu());
        for button in [&options, &recents] {
            cx.subscribe_in(button, window, |page, button, event: &GlassButtonEvent, window, cx| {
                if *event == GlassButtonEvent::MenuWanted {
                    page.present(button.clone(), window, cx);
                }
            })
            .detach();
        }
        cx.subscribe(&next, |page, _, _: &GlassButtonEvent, cx| page.go(page.depth + 1, cx)).detach();
        cx.subscribe(&host, |page, _, result: &PresentationResult, cx| page.chose(result, cx)).detach();
        Self {
            host,
            options,
            next,
            recents,
            open: None,
            favorite: true,
            order: "Date".into(),
            sort: "Recents".into(),
            depth: 1,
            last: None,
        }
    }

    fn present(&mut self, button: Entity<GlassButton>, window: &mut Window, cx: &mut Context<Self>) {
        let open = if button == self.options { Open::Options } else { Open::Sort };
        self.open = Some(open);
        let menu = self.menu(open);
        self.host.update(cx, |host, cx| host.present_menu(menu, button, window, cx));
    }

    fn menu(&self, open: Open) -> Menu {
        if open == Open::Sort {
            return Menu::new().section(["Recents", "Name", "Size"].map(|id| item(id).checked(self.sort == id)));
        }
        let order = Menu::new().section(["Name", "Date", "Size"].map(|id| item(id).checked(self.order == id)));
        Menu::new()
            .title("Options")
            .section([
                item("Copy").symbol(Symbol::COPY),
                item("Share").symbol(Symbol::SHARE).subtitle("Send to a contact"),
                item("Favorite").symbol(Symbol::HEART).checked_symbol(Symbol::HEART_FILL).checked(self.favorite),
            ])
            .section([item("Sort By").symbol(Symbol::SORT).submenu(order)])
            .section(
                MenuSection::new([
                    item("Cut").symbol(Symbol::SCISSORS),
                    item("Paste").symbol(Symbol::PASTE),
                    item("Duplicate").symbol(Symbol::DUPLICATE),
                ])
                .layout(MenuLayout::Medium),
            )
            .section([
                item("Archive").symbol(Symbol::ARCHIVE).disabled(),
                item("Delete").symbol(Symbol::TRASH).destructive(),
                item("Keep Open").symbol(Symbol::PIN).keeps_open(),
            ])
            .section([item("Recent Item").symbol(Symbol::CLOCK)])
    }

    fn chose(&mut self, result: &PresentationResult, cx: &mut Context<Self>) {
        let Some(open) = self.open else { return };
        let PresentationResult::Action(id) = result else {
            self.open = None;
            return;
        };
        match (open, id.as_ref()) {
            (Open::Sort, _) => {
                self.sort = id.clone();
                self.recents.update(cx, |button, cx| button.set_title(id.clone(), cx));
            }
            (_, "Favorite") => self.favorite = !self.favorite,
            (_, "Name" | "Date" | "Size") => self.order = id.clone(),
            _ => {}
        }
        if id != "Keep Open" {
            self.open = None;
        }
        self.last = Some(id.clone());
        cx.notify();
    }

    fn go(&mut self, depth: usize, cx: &mut Context<Self>) {
        self.depth = depth;
        cx.notify();
    }
}

fn link(id: &'static str, color: gpui::Hsla) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .h(px(44.0))
        .mx_auto()
        .px(px(16.0))
        .flex()
        .items_center()
        .rounded_full()
        .border(px(page::RING))
        .border_color(gpui::transparent_black())
        .focus_visible(move |style| style.border_color(color))
        .role(gpui::Role::Button)
        .aria_label(id)
        .text_color(color)
        .child(id)
}

impl Render for Menus {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let second = match &self.last {
            Some(last) => format!("Last menu action: {last}"),
            None => "Scroll the cards under the glass, or open the ••• menu.".into(),
        };
        let disabled =
            page::color(DynamicColor { light: Color::white(0.524, 0.45), dark: Color::white(0.55, 0.35) }, cx);
        let content = div()
            .pt(px(page::TOP + 32.0))
            .pb(px(20.0))
            .px(px(page::MARGIN))
            .flex()
            .flex_col()
            .text_size(px(15.0))
            .line_height(px(20.0))
            .child(
                div()
                    .h(px(66.0))
                    .child(div().child(format!("Navigation stack: {}", self.depth)))
                    .child(div().child(second)),
            )
            .child(link("Push next page", page::tint(cx)).tab_index(0).active(|style| style.opacity(0.2)).on_click(
                cx.listener(|page, _, _, cx| {
                    page.go(page.depth + 1, cx);
                }),
            ))
            .child(div().flex().pt(px(12.0)).child(if self.depth > 1 {
                link("Pop to first page", page::tint(cx))
                    .tab_index(0)
                    .active(|style| style.opacity(0.2))
                    .on_click(cx.listener(|page, _, _, cx| page.go(1, cx)))
            } else {
                link("Pop to first page", disabled).aria_disabled(true)
            }))
            .child(
                div()
                    .pt(px(24.0))
                    .flex()
                    .flex_col()
                    .gap(px(16.0))
                    .children(CARDS.map(|card| div().h(px(92.0)).flex_none().rounded(px(20.0)).bg(rgb(card)))),
            );
        div()
            .size_full()
            .child(div().id("cards").absolute().inset_0().overflow_y_scroll().child(content))
            .child(div().absolute().top(px(32.0)).left(px(page::MARGIN)).child(self.recents.clone()))
            .child(
                div()
                    .absolute()
                    .top(px(32.0))
                    .right(px(page::MARGIN))
                    .flex()
                    .gap(px(12.0))
                    .font_weight(FontWeight::NORMAL)
                    .child(self.next.clone())
                    .child(self.options.clone()),
            )
    }
}
