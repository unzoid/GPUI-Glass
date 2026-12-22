//! Glass over moving content.

use gpui::{Context, IntoElement, Render, Window, canvas, div, fill, prelude::*, px, rgb};
use std::time::Instant;
use uiui::geometry::{Rect, point, rect};
use uiui::glass::{Appearance, GlassGroup, GlassMaterial, GlassShape, GlassVariant};
use uiui::layer::Layer;

/// The panes of the scene: what they are made of and where they are.
const PANES: &[(GlassVariant, Rect, f64)] = &[
    (GlassVariant::Regular, rect(40.0, 30.0, 560.0, 52.0), 26.0),
    (GlassVariant::Regular, rect(624.0, 30.0, 52.0, 52.0), 26.0),
    (GlassVariant::Clear, rect(692.0, 30.0, 52.0, 52.0), 26.0),
    (GlassVariant::Clear, rect(760.0, 30.0, 300.0, 52.0), 26.0),
    (GlassVariant::Regular, rect(40.0, 120.0, 420.0, 280.0), 34.0),
    (GlassVariant::Clear, rect(500.0, 120.0, 300.0, 180.0), 34.0),
    (GlassVariant::Regular, rect(330.0, 650.0, 440.0, 72.0), 36.0),
];

pub struct GlassScene {
    appearance: Appearance,
    root: Layer,
    panes: Vec<GlassGroup>,
    /// Two shapes that swing through each other.
    drops: GlassGroup,
    started: Option<Instant>,
    counting: Option<(Instant, u64, Vec<f32>)>,
}

impl GlassScene {
    pub fn new(appearance: Appearance) -> Self {
        Self { started: Some(Instant::now()), ..Self::still(appearance) }
    }

    /// The scene at one moment, always the same.
    pub fn still(appearance: Appearance) -> Self {
        let root = Layer::new();
        let panes: Vec<_> = PANES.iter().map(|_| GlassGroup::new(1.0)).collect();
        let drops = GlassGroup::new(1.0);
        for group in panes.iter().chain([&drops]) {
            root.add_sublayer(group.layer());
        }
        for (group, (_, frame, radius)) in panes.iter().zip(PANES) {
            group.set_shapes([GlassShape::new(*frame, *radius)]);
        }
        drops.set_smoothness(30.0);
        Self { appearance, root, panes, drops, started: None, counting: None }
    }

    pub fn start_counting(&mut self) {
        self.counting = Some((Instant::now(), 0, Vec::new()));
    }

    pub fn counted(&mut self) -> String {
        let Some((since, frames, mut spent)) = self.counting.take() else { return String::new() };
        spent.sort_by(f32::total_cmp);
        let at = |part: f32| spent.get(((spent.len().max(1) - 1) as f32 * part) as usize).copied().unwrap_or(0.0);
        format!(
            "{:.1} frames per second, building the layers takes {:.3} ms (median), {:.3} ms (99%)",
            frames as f64 / since.elapsed().as_secs_f64(),
            at(0.5),
            at(0.99)
        )
    }
}

fn background(bounds: gpui::Bounds<gpui::Pixels>, time: f32, dark: bool, window: &mut Window) {
    window.paint_quad(fill(bounds, rgb(if dark { 0x101014 } else { 0xf4f4f0 })));
    let colors = [0x3a86ff, 0xffbe0b, 0xfb5607, 0x8338ec, 0x06d6a0, 0xff006e];
    let (tile, gap) = (px(148.0), px(12.0));
    let shift = px((time * 60.0) % 160.0);
    let at = |x: gpui::Pixels, y: gpui::Pixels| bounds.origin + gpui::point(x, y);
    for row in 0..7 {
        for column in 0..9 {
            let color = colors[(row * 2 + column * 3) % colors.len()];
            let x = (tile + gap) * column as f32 - px(60.0) * (row % 2) as f32;
            let y = (tile + gap) * row as f32 - shift;
            let card = gpui::Bounds::new(at(x, y), gpui::size(tile, tile));
            window.paint_quad(fill(card, rgb(color)).corner_radii(px(18.0)));
            for line in 0..4 {
                let bar = gpui::Bounds::new(
                    at(x + px(16.0), y + px(20.0 + 26.0 * line as f32)),
                    gpui::size(px(110.0 - 18.0 * line as f32), px(8.0)),
                );
                window.paint_quad(fill(bar, rgb(if line % 2 == 0 { 0xffffff } else { 0x16161c })));
            }
        }
    }
}

impl Render for GlassScene {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let time = self.started.map_or(0.35, |started| started.elapsed().as_secs_f32());
        if self.started.is_some() {
            window.request_animation_frame();
        }
        let scale = f64::from(window.scale_factor());
        for (group, (variant, frame, _)) in self.panes.iter().zip(PANES) {
            group.set_display_scale(scale);
            group.set_material(GlassMaterial::resolve(*variant, frame.size, self.appearance, scale));
        }
        let swing = 90.0 * f64::from((time * 1.3).cos());
        let drop = |x: f64| GlassShape::capsule(rect(x - 45.0, 460.0, 90.0, 90.0));
        self.drops.set_shapes([drop(300.0 - swing), drop(300.0 + swing)]);
        self.drops.set_display_scale(scale);
        self.drops.set_material(GlassMaterial::resolve(
            GlassVariant::Regular,
            drop(0.0).rect.size,
            self.appearance,
            scale,
        ));
        self.root.set_position(point(0.0, 0.0));

        let dark = self.appearance == Appearance::Dark;
        let root = self.root.clone();
        let this = cx.entity().downgrade();
        div().size_full().child(
            canvas(
                |_, _, _| {},
                move |bounds, (), window, cx| {
                    background(bounds, time, dark, window);
                    let begun = Instant::now();
                    uiui::paint(&root, bounds, window);
                    let spent = begun.elapsed().as_secs_f32() * 1000.0;
                    this.update(cx, |scene, _| {
                        if let Some((_, frames, times)) = &mut scene.counting {
                            *frames += 1;
                            times.push(spent);
                        }
                    })
                    .ok();
                },
            )
            .size_full(),
        )
    }
}
