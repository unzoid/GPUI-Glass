//! Sheets with one and with several detents.

use crate::page;
use gpui::{Context, Entity, FontWeight, Window, div, prelude::*, px, rgb};
use uiui::colors::DynamicColor;
use uiui::{Detent, GlassButton, GlassButtonEvent, PresentationHost, Sheet, Switch};

const PLACES: [(&str, &str, u32); 8] = [
    ("Lighthouse", "2.4 km · open until 18:00", 0x99ccfa),
    ("Old Harbour", "3.1 km · always open", 0xbfabf2),
    ("Dune Path", "4.8 km · always open", 0xf7c491),
    ("Glass Works", "5.2 km · opens at 10:00", 0xa6dbc2),
    ("Market Hall", "5.9 km · open until 17:00", 0xeba8ba),
    ("Observatory", "7.5 km · opens at 20:00", 0xbac9f7),
    ("Botanical Garden", "8.0 km · open until 19:00", 0xa6dbc2),
    ("West Pier", "9.3 km · always open", 0x99ccfa),
];

/// What is on every sheet of the page.
struct Places {
    done: Entity<GlassButton>,
    nearby: Entity<Switch>,
}

impl Places {
    fn new(host: Entity<PresentationHost>, cx: &mut Context<Self>) -> Self {
        let done = cx.new(|cx| GlassButton::title("Done", cx));
        cx.subscribe(&done, move |_, _, event: &GlassButtonEvent, cx| {
            if *event == GlassButtonEvent::Pressed {
                host.update(cx, |host, cx| host.dismiss(cx));
            }
        })
        .detach();
        let nearby = cx.new(|cx| Switch::new(true, cx));
        nearby.update(cx, |switch, cx| switch.set_accessibility_label("Nearby first", cx));
        Self { done, nearby }
    }
}

impl Render for Places {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let secondary = page::color(DynamicColor::SECONDARY_LABEL, cx);
        let separator = page::color(DynamicColor::SEPARATOR, cx);
        div()
            .size_full()
            .relative()
            .flex()
            .flex_col()
            .child(
                div()
                    .flex_none()
                    .h(px(76.0))
                    .px(px(20.0))
                    .pt(px(16.0))
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div().text_size(px(22.0)).line_height(px(28.0)).font_weight(FontWeight::BOLD).child("Places"),
                    )
                    .child(self.done.clone()),
            )
            .child(
                div()
                    .flex_none()
                    .h(px(52.0))
                    .px(px(20.0))
                    .flex()
                    .items_center()
                    .justify_between()
                    .child("Nearby First")
                    .child(self.nearby.clone()),
            )
            .child(div().id("places").flex_1().min_h_0().overflow_y_scroll().px(px(20.0)).pb(px(24.0)).children(
                PLACES.map(|(name, about, color)| {
                    div()
                        .h(px(64.0))
                        .flex_none()
                        .flex()
                        .items_center()
                        .gap(px(14.0))
                        .border_t_1()
                        .border_color(separator)
                        .child(div().size(px(40.0)).flex_none().rounded(px(12.0)).bg(rgb(color)))
                        .child(
                            div().child(name).child(
                                div().text_size(px(13.0)).line_height(px(18.0)).text_color(secondary).child(about),
                            ),
                        )
                }),
            ))
    }
}

pub struct Sheets {
    host: Entity<PresentationHost>,
    places: Entity<Places>,
}

impl Sheets {
    pub fn new(host: Entity<PresentationHost>, cx: &mut Context<Self>) -> Self {
        let places = cx.new(|cx| Places::new(host.clone(), cx));
        Self { host, places }
    }
}

type Change = fn(Sheet) -> Sheet;

const SAMPLES: [(&str, &[(&str, Change)]); 2] = [
    (
        "Detents",
        &[
            ("Large", |sheet| sheet),
            ("Medium and Large", |sheet| sheet.detents([Detent::Medium, Detent::Large]).grabber()),
            ("Three Heights", |sheet| {
                sheet
                    .detents([Detent::Height(px(84.0)), Detent::Medium, Detent::Large])
                    .selected(Detent::Medium)
                    .grabber()
            }),
        ],
    ),
    (
        "Options",
        &[
            ("Own Size", |sheet| sheet.size(gpui::size(px(420.0), px(420.0)))),
            ("Stays Until Done", |sheet| sheet.stays()),
        ],
    ),
];

impl Render for Sheets {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let sections = SAMPLES.map(|(heading, samples)| {
            let rows: Vec<_> = samples
                .iter()
                .map(|&(name, change)| {
                    page::row(name, name, cx).on_click(cx.listener(move |page, _, window, cx| {
                        let sheet = change(Sheet::new(page.places.clone(), "Places"));
                        page.host.update(cx, |host, cx| host.present_sheet(sheet, window, cx));
                    }))
                })
                .collect();
            let note = (heading == "Detents").then_some("Drag a sheet, flick it, or click its grabber.");
            page::section(heading, rows, note, cx)
        });
        page::scrolls("sheets").children(sections)
    }
}
