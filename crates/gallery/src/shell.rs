//! The window of the gallery: a list of pages beside the one that is shown.

use crate::buttons::{Buttons, Morph, Segments, Selects};
use crate::controls::ControlScene;
use crate::counter::Counter;
use crate::dialogs::Dialogs;
use crate::menus::Menus;
use crate::more::{Fields, GlassWords, Motion, Symbols, Trays};
use crate::popovers::Popovers;
use crate::scene::GlassScene;
use crate::sheets::Sheets;
use crate::tabs::Tabs;
use crate::{Options, page, title_bar};
use gpui::{AnyView, App, Context, Entity, FontWeight, SharedString, Window, div, prelude::*, px};
use uiui::colors::DynamicColor;
use uiui::glass::Appearance;
use uiui::{
    GlassButton, GlassButtonEvent, Menu, MenuItem, PresentationHost, PresentationResult, Switch, Symbol, Theme,
    ValueChanged,
};

const SIDEBAR: f32 = 320.0;
const TINTS: [(&str, DynamicColor); 5] = [
    ("Blue", DynamicColor::BLUE),
    ("Indigo", DynamicColor::INDIGO),
    ("Pink", DynamicColor::PINK),
    ("Orange", DynamicColor::ORANGE),
    ("Teal", DynamicColor::TEAL),
];

struct Page {
    section: &'static str,
    title: &'static str,
    symbol: Symbol,
    view: AnyView,
}

pub struct Gallery {
    focus: gpui::FocusHandle,
    pages: Vec<Page>,
    shown: usize,
    settings: Entity<GlassButton>,
    setting: bool,
    pub host: Entity<PresentationHost>,
    dark_mode: Entity<Switch>,
    bare: bool,
    font: SharedString,
    /// The font of the buttons in the title bar.
    icons: SharedString,
    pub counter: Counter,
}

impl Gallery {
    pub fn new(options: &Options, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        // Keys go to what has the focus, and Tab would do nothing without any.
        cx.on_focus_lost(window, |gallery, window, cx| {
            if gallery.host.read(cx).current().is_none() {
                window.focus(&gallery.focus, cx);
            }
        })
        .detach();
        cx.observe_window_activation(window, |_, _, cx| cx.notify()).detach();
        cx.set_global(Theme { appearance: Some(options.appearance), ..Theme::default() });
        let (appearance, moves) = (options.appearance, options.picture.is_none());
        let host = cx.new(|cx| {
            let mut host = PresentationHost::new(cx);
            let [top, bottom] = options.safe;
            let top = px(if options.bare { top } else { top.max(title_bar::HEIGHT) });
            let bottom = px(bottom);
            host.set_safe_area(gpui::Edges { top, bottom, ..Default::default() }, cx);
            host
        });
        let dark_mode = cx.new(|cx| {
            let mut toggle = Switch::new(appearance == Appearance::Dark, cx);
            toggle.set_accessibility_label("Dark mode", cx);
            toggle
        });
        cx.subscribe(&dark_mode, |gallery, _, event: &ValueChanged<bool>, cx| gallery.set_dark_mode(event.0, cx))
            .detach();
        let settings = cx.new(|cx| GlassButton::symbol(Symbol::ELLIPSIS, "Settings", cx).opens_menu());
        cx.subscribe_in(&settings, window, |gallery, button, event: &GlassButtonEvent, window, cx| {
            if *event == GlassButtonEvent::MenuWanted {
                gallery.setting = true;
                let menu = Self::menu(cx);
                gallery.host.update(cx, |host, cx| host.present_menu(menu, button.clone(), window, cx));
            }
        })
        .detach();
        cx.subscribe(&host, |gallery, _, result: &PresentationResult, cx| {
            if std::mem::take(&mut gallery.setting)
                && let PresentationResult::Action(id) = result
            {
                gallery.set(id, cx);
            }
        })
        .detach();

        let wallpapers = options.wallpaper.as_deref().map(crate::tabs::pictures).transpose();
        let wallpapers = wallpapers.expect("read the wallpapers").unwrap_or_default();
        let page = |section, title, symbol, view| Page { section, title, symbol, view };
        let pages = vec![
            page("Controls", "Controls", Symbol::SLIDERS, cx.new(|cx| ControlScene::new(appearance, moves, cx)).into()),
            page("Controls", "Tab Bar", Symbol::TABS, cx.new(|cx| Tabs::new(wallpapers, options.safe[1], cx)).into()),
            page("Controls", "Text Field", Symbol::MAGNIFYING_GLASS, cx.new(Fields::new).into()),
            page("Glass", "Buttons", Symbol::BUTTON, cx.new(Buttons::new).into()),
            page("Glass", "Morph", Symbol::PLUS, cx.new(Morph::new).into()),
            page("Glass", "Segmented Control", Symbol::SEGMENTS, cx.new(Segments::new).into()),
            page("Glass", "Select", Symbol::CHEVRONS, cx.new(|cx| Selects::new(host.clone(), window, cx)).into()),
            page("Glass", "Glass Tabs", Symbol::TABS, cx.new(GlassWords::new).into()),
            page("Presentations", "Navigation", Symbol::MENU, cx.new(|cx| Menus::new(host.clone(), window, cx)).into()),
            page("Presentations", "Dialog", Symbol::DIALOG, cx.new(|cx| Dialogs::new(host.clone(), cx)).into()),
            page(
                "Presentations",
                "Popover",
                Symbol::POPOVER,
                cx.new(|cx| Popovers::new(host.clone(), window, cx)).into(),
            ),
            page("Presentations", "Sheet", Symbol::SHEET, cx.new(|cx| Sheets::new(host.clone(), cx)).into()),
            page("Presentations", "Tray", Symbol::SHEET, cx.new(|cx| Trays::new(host.clone(), window, cx)).into()),
            page("Materials", "Motion", Symbol::SORT, cx.new(Motion::new).into()),
            page("Materials", "Symbols", Symbol::DROP, cx.new(|_| Symbols).into()),
            page("Materials", "Liquid Glass", Symbol::DROP, cx.new(|_| GlassScene::new(moves)).into()),
        ];
        let shown = pages.iter().position(|page| page.title.eq_ignore_ascii_case(&options.page)).unwrap_or(0);
        Self {
            focus,
            pages,
            shown,
            settings,
            setting: false,
            host,
            dark_mode,
            bare: options.bare,
            font: options.font.clone().unwrap_or(uiui::INTER.into()),
            icons: title_bar::icons(cx),
            counter: Counter::default(),
        }
    }

    pub fn has_page(title: &str) -> bool {
        const TITLES: [&str; 16] = [
            "Controls",
            "Tab Bar",
            "Text Field",
            "Buttons",
            "Morph",
            "Segmented Control",
            "Select",
            "Glass Tabs",
            "Navigation",
            "Dialog",
            "Popover",
            "Sheet",
            "Tray",
            "Motion",
            "Symbols",
            "Liquid Glass",
        ];
        TITLES.iter().any(|page| page.eq_ignore_ascii_case(title))
    }

    fn menu(cx: &App) -> Menu {
        let theme = cx.global::<Theme>();
        let tints = TINTS.map(|(name, color)| MenuItem::new(format!("tint {name}"), name).checked(theme.tint == color));
        let dark = theme.appearance == Some(Appearance::Dark);
        Menu::new()
            .title("Appearance")
            .section([MenuItem::new("light", "Light").checked(!dark), MenuItem::new("dark", "Dark").checked(dark)])
            .section([MenuItem::new("tint", "Tint").symbol(Symbol::DROP).submenu(Menu::new().section(tints))])
    }

    fn set(&mut self, id: &str, cx: &mut Context<Self>) {
        match id {
            "light" | "dark" => {
                let dark = id == "dark";
                self.dark_mode.update(cx, |toggle, cx| toggle.set_on(dark, true, cx));
                self.set_dark_mode(dark, cx);
            }
            _ => {
                if let Some((_, color)) = TINTS.iter().find(|(name, _)| id == format!("tint {name}")) {
                    cx.global_mut::<Theme>().tint = *color;
                    cx.refresh_windows();
                }
            }
        }
    }

    fn set_dark_mode(&mut self, dark: bool, cx: &mut Context<Self>) {
        cx.global_mut::<Theme>().appearance = Some(if dark { Appearance::Dark } else { Appearance::Light });
        cx.refresh_windows();
    }

    fn sidebar(&self, cx: &Context<Self>) -> gpui::Div {
        let mut list = div()
            .id("pages")
            .absolute()
            .inset_0()
            .top(px(page::TOP))
            .bottom(px(80.0))
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .px(px(16.0));
        let mut section = "";
        let selection = page::color(DynamicColor::TERTIARY_SYSTEM_FILL, cx);
        for (index, page) in self.pages.iter().enumerate() {
            if page.section != section {
                list = list.child(
                    div()
                        .flex_none()
                        .h(px(32.0))
                        .when(!section.is_empty(), |heading| heading.mt(px(12.0)))
                        .px(px(16.0))
                        .pt(px(4.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(page::color(DynamicColor::SECONDARY_LABEL, cx))
                        .child(page.section),
                );
                section = page.section;
            }
            list = list.child(
                div()
                    .id(page.title)
                    .flex_none()
                    .h(px(38.0))
                    .px(px(16.0 - page::RING))
                    .border(px(page::RING))
                    .border_color(gpui::transparent_black())
                    .flex()
                    .items_center()
                    .gap(px(12.0))
                    .rounded(px(19.0))
                    .role(gpui::Role::Tab)
                    .aria_label(page.title)
                    .aria_selected(index == self.shown)
                    .tab_index(0)
                    .focus_visible(|row| row.border_color(page::tint(cx)))
                    .when(index == self.shown, |row| row.bg(selection))
                    .active(move |row| row.bg(selection))
                    .on_click(cx.listener(move |gallery, _, _, cx| {
                        gallery.shown = index;
                        cx.notify();
                    }))
                    .child(page.symbol.icon(17.0, cx.global::<Theme>().tint))
                    .child(page.title),
            );
        }
        div()
            .relative()
            .flex_none()
            .w(px(SIDEBAR))
            .h_full()
            .bg(page::color(DynamicColor::SECONDARY_SYSTEM_BACKGROUND, cx))
            .child(page::title("GPUI Glass"))
            .child(div().absolute().top(px(32.0)).right(px(16.0)).child(self.settings.clone()))
            .child(list)
            .child(
                div()
                    .absolute()
                    .bottom(px(24.0))
                    .left(px(32.0))
                    .right(px(24.0))
                    .flex()
                    .items_center()
                    .justify_between()
                    .child("Dark Mode")
                    .child(self.dark_mode.clone()),
            )
    }
}

impl Render for Gallery {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let page = &self.pages[self.shown];
        let ground = if matches!(page.title, "Dialog" | "Controls" | "Sheet") {
            DynamicColor::SYSTEM_GROUPED_BACKGROUND
        } else {
            DynamicColor::SYSTEM_BACKGROUND
        };
        div()
            .id("gallery")
            .size_full()
            .flex()
            .font(gpui::font(self.font.clone()))
            .text_size(px(17.0))
            .line_height(px(22.0))
            .text_color(page::color(DynamicColor::LABEL, cx))
            .track_focus(&self.focus)
            .on_key_down(|event, window, cx| {
                if event.keystroke.key == "tab" {
                    if event.keystroke.modifiers.shift {
                        window.focus_prev(cx);
                    } else {
                        window.focus_next(cx);
                    }
                    cx.stop_propagation();
                }
            })
            .when(!self.bare, |view| view.child(self.sidebar(cx)))
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .overflow_hidden()
                    .bg(page::color(ground, cx))
                    .child(page.view.clone())
                    .when(page.title != "Liquid Glass", |view| view.child(page::title(page.title))),
            )
            .child(self.host.clone())
            .when(!self.bare, |view| view.child(title_bar::title_bar(self.icons.clone(), window, cx)))
            .child(self.counter.element())
    }
}
