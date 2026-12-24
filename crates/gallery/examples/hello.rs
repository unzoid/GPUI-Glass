//! The smallest window with a glass button and its menu.

use gpui::{App, Context, Entity, Window, WindowOptions, div, prelude::*};
use uiui::{
    GlassButton, GlassButtonEvent, Menu, MenuItem, PresentationHost, PresentationResult, Symbol, Theme,
    colors::DynamicColor, glass::Appearance,
};

struct Hello {
    more: Entity<GlassButton>,
    host: Entity<PresentationHost>,
}

impl Hello {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let host = cx.new(PresentationHost::new);
        let more = cx.new(|cx| GlassButton::symbol(Symbol::ELLIPSIS, "More", cx).opens_menu());
        cx.subscribe_in(&more, window, |hello, more, event: &GlassButtonEvent, window, cx| {
            if *event == GlassButtonEvent::MenuWanted {
                let menu = Menu::new().section([
                    MenuItem::new("copy", "Copy").symbol(Symbol::COPY),
                    MenuItem::new("delete", "Delete").symbol(Symbol::TRASH).destructive(),
                ]);
                hello.host.update(cx, |host, cx| host.present_menu(menu, more.clone(), window, cx));
            }
        })
        .detach();
        cx.subscribe(&host, |_, _, result: &PresentationResult, _| {
            if let PresentationResult::Action(id) = result {
                println!("chose {id}");
            }
        })
        .detach();
        Self { more, host }
    }
}

impl Render for Hello {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .relative()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .font(gpui::font(uiui::INTER))
            .bg(DynamicColor::SYSTEM_BACKGROUND.hsla(Appearance::Dark))
            .child(self.more.clone())
            // Last, so that menus, dialogs, popovers and sheets lie over everything else.
            .child(self.host.clone())
    }
}

fn main() {
    gpui_platform::application().run(|cx: &mut App| {
        uiui::init(cx).expect("register Inter");
        cx.set_global(Theme { appearance: Some(Appearance::Dark), ..Theme::default() });
        cx.open_window(WindowOptions::default(), |window, cx| cx.new(|cx| Hello::new(window, cx)))
            .detach_and_log_err(cx);
    });
}
