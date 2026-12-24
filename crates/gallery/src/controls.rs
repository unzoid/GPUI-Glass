//! Every control on the cards of a settings page.

use crate::page;
use gpui::{Context, Entity, Hsla, IntoElement, Render, Window, div, prelude::*, px};
use std::time::Duration;
use uiui::colors::DynamicColor;
use uiui::glass::Appearance;
use uiui::{
    ActivityIndicatorView, ActivityIndicatorViewStyle, ProgressView, ProgressViewStyle, Slider, SliderStyle, Switch,
    ValueChanged,
};

const SWITCHES: [&str; 4] = ["Wi-Fi", "Bluetooth", "Low Power Mode", "Disabled"];
const SLIDERS: [&str; 3] = ["Volume", "Brightness", "Thumbless"];
const PROGRESS: [&str; 2] = ["Default", "Bar"];

pub(crate) fn secondary_label(appearance: Appearance) -> Hsla {
    DynamicColor::SECONDARY_LABEL.with_alpha(0.78).hsla(appearance)
}

pub(crate) fn percentage(value: f64, appearance: Appearance) -> gpui::Div {
    // Keep the digits aligned while dragging, including in the sheet and popover.
    static DIGITS: std::sync::LazyLock<gpui::FontFeatures> =
        std::sync::LazyLock::new(|| gpui::FontFeatures::new([(gpui::FontFeatureTag::expect_valid(*b"tnum"), 1)]));
    div()
        .font_features(DIGITS.clone())
        .font_weight(gpui::FontWeight::MEDIUM)
        .text_color(secondary_label(appearance))
        .child(format!("{:.0}%", value * 100.0))
}

pub struct ControlScene {
    appearance: Appearance,
    switches: [Entity<Switch>; 4],
    pub(crate) sliders: [Entity<Slider>; 3],
    progress: [Entity<ProgressView>; 2],
    indicators: [Entity<ActivityIndicatorView>; 2],
    running: Entity<Switch>,
}

impl ControlScene {
    pub fn new(appearance: Appearance, moves: bool, cx: &mut Context<Self>) -> Self {
        let switches = [true, false, true, false].map(|on| cx.new(|cx| Switch::new(on, cx)));
        switches[2].update(cx, |switch, cx| switch.set_on_tint(DynamicColor::ORANGE, cx));
        switches[3].update(cx, |switch, cx| switch.set_enabled(false, cx));
        for (switch, name) in switches.iter().zip(SWITCHES) {
            switch.update(cx, |s, cx| s.set_accessibility_label(name, cx));
        }
        let sliders = [0.62, 0.35, 0.8].map(|value| cx.new(|cx| Slider::new(value, cx)));
        sliders[1].update(cx, |s, cx| s.set_minimum_track_tint(Some(DynamicColor::ORANGE), cx));
        sliders[2].update(cx, |s, cx| {
            s.set_style(SliderStyle::Thumbless, cx);
            s.set_minimum_track_tint(Some(DynamicColor::INDIGO), cx);
        });
        let progress =
            [ProgressViewStyle::Default, ProgressViewStyle::Bar].map(|style| cx.new(|cx| ProgressView::new(style, cx)));
        for (i, bar) in progress.iter().enumerate() {
            let value = sliders[i].read(cx).value();
            bar.update(cx, |bar, cx| {
                bar.set_accessibility_label(PROGRESS[i], cx);
                bar.set_progress(value, false, cx);
                if i == 1 {
                    bar.set_progress_tint(Some(DynamicColor::ORANGE), cx);
                }
            });
        }
        for (i, slider) in sliders.iter().enumerate() {
            slider.update(cx, |s, cx| s.set_accessibility_label(SLIDERS[i], cx));
            cx.subscribe(slider, move |scene, _, event: &ValueChanged<f64>, cx| {
                if let Some(bar) = scene.progress.get(i) {
                    bar.update(cx, |bar, cx| bar.set_progress(event.0, true, cx));
                }
                cx.notify();
            })
            .detach();
        }
        let indicators = [ActivityIndicatorViewStyle::Medium, ActivityIndicatorViewStyle::Large].map(|style| {
            cx.new(|cx| {
                let mut indicator = ActivityIndicatorView::new(style, cx);
                indicator.set_hides_when_stopped(false, cx);
                indicator.set_accessibility_label(
                    if style == ActivityIndicatorViewStyle::Medium { "Medium" } else { "Large" },
                    cx,
                );
                indicator.start_animating(cx);
                indicator
            })
        });
        indicators[1].update(cx, |a, cx| a.set_color(Some(DynamicColor::BLUE), cx));
        let running = cx.new(|cx| Switch::new(true, cx));
        running.update(cx, |s, cx| s.set_accessibility_label("Animate indicators", cx));
        cx.subscribe(&running, |scene, _, event: &ValueChanged<bool>, cx| {
            for indicator in &scene.indicators {
                indicator.update(cx, |a, cx| if event.0 { a.start_animating(cx) } else { a.stop_animating(cx) });
            }
        })
        .detach();
        if moves && std::env::args().any(|argument| argument == "--seconds") {
            Self::play(cx);
        }
        Self { appearance, switches, sliders, progress, indicators, running }
    }

    /// Changes the controls again and again, for measurements.
    fn play(cx: &mut Context<Self>) {
        cx.spawn(async move |scene, cx| {
            loop {
                cx.background_executor().timer(Duration::from_millis(400)).await;
                let played = scene.update(cx, |scene, cx| {
                    for switch in &scene.switches {
                        switch.update(cx, |switch, cx| switch.set_on(!switch.is_on(), true, cx));
                    }
                    for (i, slider) in scene.sliders.iter().enumerate() {
                        let next = 1.0 - slider.read(cx).value();
                        slider.update(cx, |s, cx| s.set_value(next, true, cx));
                        if let Some(bar) = scene.progress.get(i) {
                            bar.update(cx, |p, cx| p.set_progress(next, true, cx));
                        }
                    }
                    cx.notify();
                });
                if played.is_err() {
                    return;
                }
            }
        })
        .detach();
    }

    fn color(&self, color: DynamicColor) -> Hsla {
        color.hsla(self.appearance)
    }

    fn card(&self, title: &'static str, cx: &gpui::App) -> gpui::Div {
        div()
            .flex()
            .flex_col()
            .gap(px(14.0))
            .p(px(20.0))
            .relative()
            .child(page::card(DynamicColor::SECONDARY_SYSTEM_GROUPED_BACKGROUND, 1.0, 26.0, cx))
            .child(
                div()
                    .text_size(px(14.0))
                    .line_height(px(21.0))
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .text_color(secondary_label(self.appearance))
                    .child(title),
            )
    }

    fn row(&self, title: impl IntoElement, control: impl IntoElement) -> gpui::Div {
        div().flex().items_center().justify_between().gap(px(24.0)).child(title).child(control)
    }
}

impl Render for ControlScene {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.appearance = super::appearance(cx);
        let switches = SWITCHES.into_iter().zip(&self.switches).map(|(name, switch)| self.row(name, switch.clone()));
        let sliders = SLIDERS.into_iter().zip(&self.sliders).map(|(name, slider)| {
            let value = percentage(slider.read(cx).value(), self.appearance).text_size(px(15.0));
            div().flex().flex_col().gap(px(8.0)).child(self.row(name, value)).child(slider.clone())
        });
        let progress = PROGRESS
            .into_iter()
            .zip(&self.progress)
            .map(|(name, bar)| div().flex().flex_col().gap(px(10.0)).child(name).child(bar.clone()));
        let column = || div().flex().flex_col().flex_1().min_w_0().gap(px(20.0));
        div()
            .size_full()
            .flex()
            .gap(px(20.0))
            .p(px(page::MARGIN))
            .pt(px(page::TOP))
            .text_size(px(17.0))
            .line_height(px(22.0))
            .text_color(self.color(DynamicColor::LABEL))
            .bg(self.color(DynamicColor::SYSTEM_GROUPED_BACKGROUND))
            .child(
                column().child(self.card("Switch", cx).h(px(301.0)).justify_between().children(switches)).child(
                    self.card("Activity Indicator", cx)
                        .h(px(170.0))
                        .justify_between()
                        .child(self.row("Animate", self.running.clone()))
                        .child(div().flex().items_center().gap(px(22.0)).children(self.indicators.iter().cloned())),
                ),
            )
            .child(
                column()
                    .child(self.card("Slider", cx).h(px(301.0)).children(sliders))
                    .child(self.card("Progress View", cx).h(px(170.0)).children(progress)),
            )
    }
}
