//! Draws layers with GPUI's real renderer and looks at the pixels.
#![cfg(any(target_os = "windows", target_os = "linux"))]

use gpui::{
    AppContext as _, Bounds, Context, IntoElement, ParentElement as _, Pixels, Render, Styled as _, Window, canvas,
    fill, px, rgb, size,
};
use std::rc::Rc;
use uiui_render::color::{Color, ColorMatrix, rgba};
use uiui_render::filter::Filter;
use uiui_render::geometry::{Rect, point, rect};
use uiui_render::glass::{ForegroundInputs, GlassInputs};
use uiui_render::layer::{
    BackdropLayer, Capture, CompositingMode, Contents, CornerCurve, Highlight, Layer, PortalLayer, SdfEffect,
    SdfElementLayer, SdfLayer, Shadow, ShadowPlacement,
};
use uiui_render::{capture, paint};

const SIDE: usize = 128;

type Painter = Rc<dyn Fn(Bounds<Pixels>, &mut Window)>;

struct Canvas(Painter);

impl Render for Canvas {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let painter = self.0.clone();
        canvas(|_, _, _| {}, move |bounds, (), window, _| painter(bounds, window)).size_full()
    }
}

struct Picture(Vec<[u8; 4]>);

impl Picture {
    /// Red, green and blue.
    fn at(&self, x: usize, y: usize) -> [u8; 3] {
        let [b, g, r, _] = self.0[y * SIDE + x];
        [r, g, b]
    }

    #[track_caller]
    fn assert(&self, x: usize, y: usize, expected: u32) {
        let expected = [expected >> 16, expected >> 8, expected].map(|v| v as u8);
        let found = self.at(x, y);
        let close = found.iter().zip(expected).all(|(&a, b)| a.abs_diff(b) <= 2);
        assert!(close, "{found:02x?} at {x}, {y} instead of {expected:02x?}");
    }
}

fn draw(painter: impl Fn(Bounds<Pixels>, &mut Window) + 'static) -> Picture {
    draw_with(painter, Canvas)
}

/// With `UIUI_WGPU` set and the feature `wgpu`, what other systems draw with is tested on Windows.
fn renderer() -> anyhow::Result<Option<Box<dyn gpui::PlatformHeadlessRenderer>>> {
    #[cfg(feature = "wgpu")]
    if std::env::var_os("UIUI_WGPU").is_some() {
        return Ok(Some(Box::new(gpui_renderer_wgpu::WgpuHeadlessRenderer::new()?)));
    }
    gpui_platform::current_headless_renderer()
}

fn draw_with<V: Render>(painter: impl Fn(Bounds<Pixels>, &mut Window) + 'static, view: fn(Painter) -> V) -> Picture {
    let mut cx = gpui::TestAppContext::builder()
        .with_text_system(gpui_platform::current_text_system())
        .with_renderer_factory(renderer)
        .build();
    let side = px(SIDE as f32);
    let painter: Painter = Rc::new(painter);
    let window = cx.open_headless_window(size(side, side), |_, cx| cx.new(|_| view(painter))).unwrap();
    cx.platform().window(window.into()).unwrap().simulate_scale_factor_change(1.0);
    cx.run_until_parked();
    let image = cx.capture_screenshot(window.into()).unwrap();
    assert_eq!(image.pixels().len(), SIDE * SIDE);
    Picture(image.pixels().to_vec())
}

fn quad(window: &mut Window, frame: Rect, color: u32) {
    let [x, y] = [frame.origin.x, frame.origin.y].map(|v| px(v as f32));
    let [width, height] = [frame.size.width, frame.size.height].map(|v| px(v as f32));
    window.paint_quad(fill(Bounds::new(gpui::point(x, y), size(width, height)), rgb(color)));
}

struct Faded(Painter);

impl Render for Faded {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let painter = self.0.clone();
        let layers = canvas(|_, _, _| {}, move |bounds, (), window, _| painter(bounds, window)).size_full();
        gpui::div().size_full().bg(rgb(0x000000)).child(gpui::div().size_full().opacity(0.5).child(layers))
    }
}

/// The layers over GPUI's own red and green halves.
fn over_halves(root: Layer) -> Picture {
    draw(move |bounds, window| {
        quad(window, rect(0.0, 0.0, 64.0, 128.0), 0xff0000);
        quad(window, rect(64.0, 0.0, 64.0, 128.0), 0x00ff00);
        paint(&root, bounds.origin, bounds, window);
    })
}

fn filled(frame: Rect, color: Color) -> Layer {
    let layer = Layer::new();
    layer.set_frame(frame);
    layer.set_background(color);
    layer
}

const WHOLE: Rect = rect(0.0, 0.0, 128.0, 128.0);

#[test]
fn layers_lie_between_what_gpui_paints_before_and_after() {
    let layer = filled(rect(20.0, 20.0, 80.0, 80.0), Color::hex(0x0000ff));
    let picture = draw(move |bounds, window| {
        quad(window, WHOLE, 0xff0000);
        paint(&layer, bounds.origin, bounds, window);
        quad(window, rect(50.0, 50.0, 20.0, 20.0), 0xffffff);
    });
    picture.assert(10, 10, 0xff0000);
    picture.assert(20, 20, 0x0000ff);
    picture.assert(99, 99, 0x0000ff);
    picture.assert(100, 100, 0xff0000);
    picture.assert(60, 60, 0xffffff);
}

/// GPUI draws what shares a layer of its own by kind, all quads at once. Not around a pass.
#[test]
fn the_order_holds_inside_a_layer_of_gpui() {
    let layer = filled(rect(20.0, 20.0, 80.0, 80.0), rgba(0.0, 0.0, 1.0, 0.5));
    let picture = draw(move |bounds, window| {
        window.paint_layer(|window| {
            quad(window, WHOLE, 0xff0000);
            paint(&layer, bounds.origin, bounds, window);
            quad(window, rect(50.0, 50.0, 20.0, 20.0), 0xffffff);
            paint(&layer, bounds.origin, bounds, window);
        });
    });
    picture.assert(10, 10, 0xff0000);
    picture.assert(30, 30, 0x4000bf);
    picture.assert(60, 60, 0x8080ff);
}

#[test]
fn nothing_is_drawn_outside_of_what_is_visible() {
    let layer = filled(rect(0.0, 0.0, 40.0, 128.0), Color::WHITE);
    let picture = draw(move |_, window| {
        quad(window, WHOLE, 0xff0000);
        let visible = Bounds::new(gpui::point(px(32.0), px(32.0)), size(px(32.0), px(32.0)));
        paint(&layer, gpui::point(px(8.0), px(0.0)), visible, window);
    });
    picture.assert(31, 40, 0xff0000);
    picture.assert(32, 40, 0xffffff);
    picture.assert(47, 63, 0xffffff);
    picture.assert(48, 63, 0xff0000);
    picture.assert(40, 64, 0xff0000);
}

#[test]
fn a_faded_layer_fades_as_one() {
    let layer = filled(rect(0.0, 0.0, 100.0, 100.0), Color::WHITE);
    layer.set_opacity(0.5);
    layer.add_sublayer(&filled(rect(0.0, 0.0, 50.0, 50.0), Color::BLACK));
    let picture = over_halves(layer);
    // Black covers the white below it before both fade.
    picture.assert(20, 20, 0x800000);
    picture.assert(20, 80, 0xff8080);
}

#[test]
fn a_layer_cuts_a_hole_into_its_group_only() {
    let root = Layer::new();
    root.set_isolates(true);
    root.add_sublayer(&filled(WHOLE, Color::WHITE));
    let hole = filled(rect(32.0, 32.0, 16.0, 16.0), Color::BLACK);
    hole.set_compositing_mode(CompositingMode::DestinationOut);
    root.add_sublayer(&hole);
    let picture = over_halves(root);
    picture.assert(20, 20, 0xffffff);
    picture.assert(40, 40, 0xff0000);
}

#[test]
fn a_layer_shows_what_gpui_painted_somewhere_else() {
    let picture = draw(|bounds, window| {
        quad(window, rect(0.0, 0.0, 128.0, 128.0), 0xff0000);
        let taken = Rc::new(Capture::default());
        let from = Bounds::new(gpui::point(px(8.0), px(8.0)), size(px(32.0), px(32.0)));
        capture(&taken, from, Color::CLEAR, window, |window| {
            quad(window, rect(8.0, 8.0, 16.0, 32.0), 0x00ff00);
            // What leaves the captured bounds is lost.
            quad(window, rect(8.0, 36.0, 16.0, 32.0), 0x0000ff);
        });
        let layer = Layer::new();
        layer.set_frame(rect(64.0, 64.0, 64.0, 64.0));
        layer.set_contents(Contents::Capture(taken));
        layer.set_opacity(0.5);
        paint(&layer, bounds.origin, bounds, window);
    });
    // The place it was painted at shows what was there before.
    for at in [(10, 10), (30, 20), (12, 50)] {
        picture.assert(at.0, at.1, 0xff0000);
    }
    // Twice as large, half as opaque, and clear where nothing was painted.
    picture.assert(70, 70, 0x808000);
    picture.assert(90, 110, 0x808000);
    picture.assert(100, 70, 0xff0000);
    picture.assert(70, 126, 0x800080);
}

#[test]
fn glass_in_a_capture_sees_its_ground() {
    let picture = draw(|bounds, window| {
        quad(window, rect(0.0, 0.0, 128.0, 128.0), 0xff0000);
        let taken = Rc::new(Capture::default());
        let from = Bounds::new(gpui::point(px(0.0), px(0.0)), size(px(64.0), px(64.0)));
        capture(&taken, from, Color::hex(0x0000ff), window, |window| {
            quad(window, rect(16.0, 16.0, 16.0, 32.0), 0x00ff00);
            let backdrop = BackdropLayer::new();
            backdrop.set_frame(rect(8.0, 8.0, 48.0, 48.0));
            paint(&backdrop, bounds.origin, bounds, window);
        });
        let layer = Layer::new();
        layer.set_frame(rect(64.0, 64.0, 64.0, 64.0));
        layer.set_contents(Contents::Capture(taken));
        paint(&layer, bounds.origin, bounds, window);
    });
    picture.assert(84, 84, 0x00ff00);
    picture.assert(110, 100, 0x0000ff);
    // The ground itself is not part of the picture.
    picture.assert(68, 68, 0xff0000);
}

#[test]
fn a_mask_shows_its_layer_where_it_is_opaque() {
    let layer = filled(WHOLE, Color::WHITE);
    layer.set_mask(Some(filled(rect(10.0, 10.0, 20.0, 20.0), Color::BLACK)));
    let picture = over_halves(layer);
    picture.assert(15, 15, 0xffffff);
    picture.assert(35, 15, 0xff0000);
}

#[test]
fn rounded_bounds_clip_what_is_inside() {
    let layer = Layer::new();
    layer.set_frame(rect(0.0, 0.0, 60.0, 60.0));
    layer.set_corner_radius(30.0);
    layer.set_corner_curve(CornerCurve::Continuous);
    layer.set_masks_to_bounds(true);
    layer.add_sublayer(&filled(WHOLE, Color::WHITE));
    let picture = over_halves(layer);
    picture.assert(30, 30, 0xffffff);
    picture.assert(2, 2, 0xff0000);
    picture.assert(30, 1, 0xffffff);
    picture.assert(61, 30, 0xff0000);
}

#[test]
fn a_blurred_plain_backdrop_stays_the_same_up_to_the_edge() {
    for scale in [1.0, 0.5, 0.25, 0.125] {
        let backdrop = BackdropLayer::new();
        backdrop.set_frame(rect(0.0, 0.0, 40.0, 128.0));
        backdrop.set_scale(scale);
        backdrop.set_filters(vec![Filter::Blur { radius: 4.0 }]);
        let picture = over_halves((*backdrop).clone());
        for (x, y) in [(0, 0), (20, 64), (39, 127)] {
            picture.assert(x, y, 0xff0000);
        }
    }
}

#[test]
fn a_blur_mixes_both_sides_equally() {
    let backdrop = BackdropLayer::new();
    backdrop.set_frame(WHOLE);
    backdrop.set_filters(vec![Filter::Blur { radius: 6.0 }]);
    let picture = over_halves((*backdrop).clone());
    let [red, green, _] = picture.at(63, 64);
    let [other_red, other_green, _] = picture.at(64, 64);
    assert!(red.abs_diff(other_green) <= 2 && green.abs_diff(other_red) <= 2);
    assert!((100..160).contains(&red), "{red}");
    picture.assert(20, 64, 0xff0000);
}

#[test]
fn a_backdrop_in_a_group_sees_the_group_and_what_is_below_it() {
    let invert = ColorMatrix([
        -1.0, 0.0, 0.0, 0.0, 1.0, //
        0.0, -1.0, 0.0, 0.0, 1.0, //
        0.0, 0.0, -1.0, 0.0, 1.0, //
        0.0, 0.0, 0.0, 1.0, 0.0,
    ]);
    let group = Layer::new();
    group.set_mask(Some(filled(WHOLE, Color::BLACK)));
    group.add_sublayer(&filled(rect(0.0, 0.0, 128.0, 30.0), Color::hex(0x0000ff)));
    let backdrop = BackdropLayer::new();
    backdrop.set_frame(WHOLE);
    backdrop.set_filters(vec![Filter::ColorMatrix(invert)]);
    group.add_sublayer(&backdrop);
    let picture = over_halves(group);
    picture.assert(10, 10, 0xffff00);
    picture.assert(10, 60, 0x00ffff);
    picture.assert(100, 60, 0xff00ff);
}

fn glass(frame: Rect, radius: f64, inputs: GlassInputs, scale: f64) -> Layer {
    let element = SdfElementLayer::new();
    element.set_frame(frame);
    element.set_corner_radius(radius);
    element.set_corner_curve(CornerCurve::Continuous);
    let shape = SdfLayer::new();
    shape.set_draws_in_parent(false);
    shape.add_sublayer(&element);
    let backdrop = BackdropLayer::new();
    backdrop.set_frame(frame);
    backdrop.set_scale(scale);
    backdrop.set_margin(20.0);
    backdrop.set_filters(vec![Filter::GlassBackground { inputs: Box::new(inputs), shape: shape.clone() }]);
    let root = Layer::new();
    root.add_sublayer(&shape);
    root.add_sublayer(&backdrop);
    root
}

#[test]
fn flat_glass_changes_nothing() {
    let flat = GlassInputs { inner_refraction_amount: 0.0, ..Default::default() };
    let picture = over_halves(glass(rect(20.0, 20.0, 88.0, 60.0), 30.0, flat, 1.0));
    for (x, y, color) in [(40, 50, 0xff0000), (63, 50, 0xff0000), (64, 50, 0x00ff00), (30, 22, 0xff0000)] {
        picture.assert(x, y, color);
    }
}

#[test]
fn glass_bends_what_is_near_its_edge() {
    // The left edge of the pane lies on the border of the colours, and the bend reads further in.
    let picture = over_halves(glass(rect(60.0, 20.0, 60.0, 80.0), 10.0, GlassInputs::default(), 1.0));
    picture.assert(58, 60, 0xff0000);
    picture.assert(61, 60, 0x00ff00);
}

#[test]
fn panes_look_the_same_whatever_is_drawn_together_with_them() {
    let pane = |frame: Rect, tint| glass(frame, 10.0, GlassInputs { face_fill: tint, ..Default::default() }, 1.0);
    let over_ground = |panes: Vec<Layer>| {
        draw(move |bounds, window| {
            for stripe in 0..16 {
                let color = if stripe % 2 == 0 { 0xff8000 } else { 0x0040ff };
                quad(window, rect(stripe as f64 * 8.0, 0.0, 8.0, 128.0), color);
            }
            for pane in &panes {
                paint(pane, bounds.origin, bounds, window);
            }
        })
    };
    let left = || pane(rect(10.0, 10.0, 30.0, 30.0), rgba(1.0, 1.0, 1.0, 0.25));
    let right = || pane(rect(90.0, 10.0, 30.0, 30.0), rgba(0.0, 0.0, 0.0, 0.25));
    let (both, first, second) =
        (over_ground(vec![left(), right()]), over_ground(vec![left()]), over_ground(vec![right()]));
    for y in 0..SIDE {
        for x in 0..SIDE {
            let alone = if x < SIDE / 2 { &first } else { &second };
            assert_eq!(both.at(x, y), alone.at(x, y), "at {x}, {y}");
        }
    }

    // A pane on another one shows it.
    let green = || pane(rect(10.0, 50.0, 60.0, 60.0), rgba(0.0, 1.0, 0.0, 1.0));
    let clear = || pane(rect(20.0, 60.0, 40.0, 40.0), rgba(0.0, 0.0, 0.0, 0.0));
    let below = over_ground(vec![right(), green(), clear()]);
    below.assert(40, 80, 0x00ff00);
}

#[test]
fn a_field_of_two_shapes_is_as_sharp_as_one() {
    let element = |frame| {
        let element = SdfElementLayer::new();
        element.set_frame(frame);
        element
    };
    let inputs = GlassInputs { inner_refraction_amount: 0.0, face_fill: Color::BLACK, ..Default::default() };
    let shape = SdfLayer::new();
    shape.set_draws_in_parent(false);
    shape.add_sublayer(&element(rect(10.0, 10.0, 30.0, 30.0)));
    shape.add_sublayer(&element(rect(30.0, 10.0, 30.0, 30.0)));
    let backdrop = BackdropLayer::new();
    backdrop.set_frame(rect(10.0, 10.0, 50.0, 30.0));
    backdrop.set_filters(vec![Filter::GlassBackground { inputs: Box::new(inputs), shape: shape.clone() }]);
    let root = Layer::new();
    root.add_sublayer(&shape);
    root.add_sublayer(&backdrop);
    let picture = over_halves(root);
    picture.assert(9, 20, 0xff0000);
    for x in [10, 25, 35, 45, 59] {
        picture.assert(x, 20, 0x000000);
    }
    picture.assert(60, 20, 0xff0000);
    picture.assert(25, 41, 0xff0000);
}

/// A white box on the red half, with filters that may end in a displacement by nothing.
fn filtered_box(frame: Rect, blur: Option<f64>, displaced: bool) -> Picture {
    let element = SdfElementLayer::new();
    element.set_frame(rect(12.0, 12.0, 100.0, 100.0));
    let map = SdfLayer::new();
    map.set_draws_in_parent(false);
    map.set_effect(SdfEffect::Displacement { height: 10.0, curvature: 1.0, angle: 0.0, mask_offset: 0.0 });
    map.add_sublayer(&element);
    let content = Layer::new();
    content.add_sublayer(&filled(frame, Color::WHITE));
    let mut filters = Vec::new();
    filters.extend(blur.map(|radius| Filter::Blur { radius }));
    if displaced {
        filters.push(Filter::Displacement { amount: 0.0, map: (*map).clone() });
    }
    content.set_filters(filters);
    let root = Layer::new();
    root.add_sublayer(&map);
    root.add_sublayer(&content);
    over_halves(root)
}

#[test]
fn displacing_sparse_content_does_not_stretch_its_border() {
    // A morph always has both filters, and its blur ends at nothing.
    for blur in [None, Some(0.0), Some(0.5), Some(2.0)] {
        let picture = filtered_box(rect(30.0, 50.0, 20.0, 16.0), blur, true);
        if blur < Some(1.0) {
            picture.assert(40, 58, 0xffffff);
        }
        picture.assert(40, 32, 0xff0000);
        picture.assert(22, 58, 0xff0000);
    }
}

#[test]
fn blurred_content_fades_into_nothing_past_its_edge() {
    let picture = filtered_box(rect(30.0, 30.0, 24.0, 60.0), Some(3.0), false);
    let green = |x: usize| i32::from(picture.at(x, 58)[1]);
    // Half of the light is left right at the edge, as much is lost inside as is found outside.
    assert!((green(29) + green(30) - 255).abs() <= 12, "{} and {}", green(29), green(30));
    assert!((14..30).all(|x| green(x) <= green(x + 1)));
    assert!(green(24) < 14 && green(20) < 2, "{} and {}", green(24), green(20));
}

#[test]
fn a_displacement_moves_only_the_edge() {
    let element = SdfElementLayer::new();
    element.set_frame(rect(34.0, 34.0, 60.0, 60.0));
    let map = SdfLayer::new();
    map.set_draws_in_parent(false);
    map.set_effect(SdfEffect::Displacement { height: 10.0, curvature: 1.0, angle: 0.0, mask_offset: 0.0 });
    map.add_sublayer(&element);
    let content = Layer::new();
    content.add_sublayer(&filled(WHOLE, Color::WHITE));
    content.add_sublayer(&filled(rect(0.0, 0.0, 30.0, 128.0), Color::BLACK));
    content.set_filters(vec![Filter::Displacement { amount: 20.0, map: (*map).clone() }]);
    let root = Layer::new();
    root.add_sublayer(&map);
    root.add_sublayer(&content);
    let picture = over_halves(root);
    // Outside of the shape nothing is left.
    picture.assert(30, 64, 0xff0000);
    // The left edge looks 20 points further out and finds black.
    picture.assert(35, 64, 0x000000);
    picture.assert(64, 64, 0xffffff);
}

#[test]
fn a_highlight_lights_the_top_edge() {
    let element = SdfElementLayer::new();
    element.set_frame(rect(20.0, 20.0, 88.0, 88.0));
    let light = SdfLayer::new();
    light.add_sublayer(&element);
    light.set_effect(SdfEffect::KeyFillHighlight(Highlight {
        color: Color::WHITE,
        height: 1.0,
        angle: 0.0,
        spread: 1.4,
        amount: 0.5,
        curvature: 0.75,
        diffuse_height_scale: 8.0,
        diffuse_amount_scale: 0.15,
        diffuse_spread_scale: 0.65,
    }));
    let picture = over_halves((*light).clone());
    let [_, green, _] = picture.at(40, 20);
    assert!(green > 100, "{green}");
    picture.assert(40, 64, 0xff0000);
    picture.assert(40, 17, 0xff0000);
}

#[test]
fn a_portal_shows_a_hidden_source_somewhere_else() {
    let root = Layer::new();
    let source = filled(rect(0.0, 0.0, 20.0, 20.0), Color::WHITE);
    let portal = PortalLayer::new();
    portal.set_frame(rect(80.0, 80.0, 20.0, 20.0));
    portal.set_source(Some(&source));
    portal.set_hides_source(true);
    root.add_sublayer(&source);
    root.add_sublayer(&portal);
    let picture = over_halves(root);
    picture.assert(10, 10, 0xff0000);
    picture.assert(90, 90, 0xffffff);
}

#[test]
fn a_shadow_is_darkest_at_its_shape() {
    let layer = Layer::new();
    layer.set_frame(rect(20.0, 20.0, 30.0, 30.0));
    layer.set_shadow(Shadow {
        color: rgba(0.0, 0.0, 0.0, 1.0),
        opacity: 1.0,
        radius: 4.0,
        offset: point(0.0, 0.0),
        placement: ShadowPlacement::Around,
    });
    let picture = over_halves(layer.clone());
    picture.assert(35, 35, 0xff0000);
    let red = |x: usize| picture.at(x, 35)[0];
    assert!(red(17) < red(14) && red(14) < red(10), "{} {} {}", red(17), red(14), red(10));
    // Half of the shadow at the edge itself.
    assert!((100..175).contains(&red(19)), "{}", red(19));
}

#[test]
fn a_moved_shadow_still_leaves_out_its_layer() {
    let layer = Layer::new();
    layer.set_frame(rect(20.0, 20.0, 30.0, 30.0));
    layer.set_shadow(Shadow {
        opacity: 1.0,
        radius: 1.0,
        offset: point(0.0, 10.0),
        placement: ShadowPlacement::Around,
        ..Default::default()
    });
    let picture = over_halves(layer);
    picture.assert(35, 48, 0xff0000);
    picture.assert(35, 52, 0x000000);
}

#[test]
fn an_inner_shadow_falls_from_the_edge_it_is_moved_away_from() {
    let layer = Layer::new();
    layer.set_frame(rect(10.0, 10.0, 40.0, 40.0));
    layer.set_shadow(Shadow {
        opacity: 1.0,
        radius: 1.0,
        offset: point(0.0, 8.0),
        placement: ShadowPlacement::Inside,
        ..Default::default()
    });
    let picture = over_halves(layer);
    picture.assert(30, 8, 0xff0000);
    picture.assert(30, 12, 0x000000);
    picture.assert(30, 24, 0xff0000);
    picture.assert(30, 46, 0xff0000);
}

/// The foreground of a pane whose left edge lies on the border of the two colours.
fn foreground(aberration: f64) -> Picture {
    let frame = rect(60.0, 20.0, 60.0, 80.0);
    let element = SdfElementLayer::new();
    element.set_frame(frame);
    let shape = SdfLayer::new();
    shape.set_draws_in_parent(false);
    shape.add_sublayer(&element);
    let backdrop = BackdropLayer::new();
    backdrop.set_frame(frame);
    backdrop.set_filters(vec![Filter::GlassForeground {
        inputs: ForegroundInputs {
            refraction_amount: 0.0,
            refraction_height: 16.0,
            refraction_offset: 0.0,
            aberration_amount: aberration,
            aberration_height: 20.0,
            aberration_offset: 0.0,
            aberration_angle: std::f64::consts::FRAC_PI_2,
            edge_distances: [-14.0, 0.0],
            edge_opacities: [1.0, 0.0],
        },
        shape: shape.clone(),
    }]);
    let root = Layer::new();
    root.add_sublayer(&shape);
    root.add_sublayer(&backdrop);
    over_halves(root)
}

#[test]
fn a_foreground_splits_colours_along_the_edge_only() {
    let [plain, split] = [foreground(0.0), foreground(8.0)];
    for (x, y) in [(50, 60), (90, 60), (64, 60)] {
        plain.assert(x, y, if x < 64 { 0xff0000 } else { 0x00ff00 });
    }
    // Red is read on one side of the pixel, green around it.
    let [red, green, _] = split.at(64, 60);
    assert!(red > 40 || green < 215, "{red} {green}");
    split.assert(50, 60, 0xff0000);
    split.assert(90, 60, 0x00ff00);
}

fn draw_over_black(scale: f32, root: Layer) -> (usize, Vec<[u8; 4]>) {
    let mut cx = gpui::TestAppContext::builder()
        .with_text_system(gpui_platform::current_text_system())
        .with_renderer_factory(renderer)
        .build();
    let side = px(SIDE as f32);
    let painter: Painter = Rc::new(move |bounds, window| {
        quad(window, WHOLE, 0x000000);
        paint(&root, bounds.origin, bounds, window);
    });
    let window = cx.open_headless_window(size(side, side), |_, cx| cx.new(|_| Canvas(painter))).unwrap();
    cx.platform().window(window.into()).unwrap().simulate_scale_factor_change(scale);
    cx.run_until_parked();
    let image = cx.capture_screenshot(window.into()).unwrap();
    let width = image.size().width.0 as usize;
    (width, image.pixels().to_vec())
}

fn intermediate_lumas(pixels: &[[u8; 4]]) -> Vec<u8> {
    let mut vals: Vec<u8> = pixels.iter().map(|p| p[2]).filter(|&r| r > 8 && r < 247).collect();
    vals.sort_unstable();
    vals.dedup();
    vals
}

#[test]
fn curved_shape_is_smoothly_antialiased_at_1x_and_2x() {
    for scale in [1.0f32, 2.0] {
        let layer = filled(rect(24.0, 24.0, 80.0, 80.0), Color::WHITE);
        layer.set_corner_radius(40.0);
        layer.set_corner_curve(CornerCurve::Continuous);
        let (width, pixels) = draw_over_black(scale, layer);
        let levels = intermediate_lumas(&pixels);
        assert!(levels.len() >= 12, "expected rich AA ramp at {scale}x, got {} levels: {levels:?}", levels.len());
        // Pixel-aligned tangent interior stays crisp with no inward halo.
        let s = scale as usize;
        let center = pixels[(64 * s) * width + (64 * s)];
        assert_eq!(center[2], 255);
        let top_inside = pixels[(24 * s + 1) * width + (64 * s)];
        assert_eq!(top_inside[2], 255, "inward halo at {scale}x: {top_inside:?}");
    }
}

#[test]
fn rounded_clip_mask_is_smoothly_antialiased() {
    let clip = Layer::new();
    clip.set_frame(rect(20.0, 20.0, 88.0, 88.0));
    clip.set_corner_radius(20.0);
    clip.set_corner_curve(CornerCurve::Continuous);
    clip.set_masks_to_bounds(true);
    clip.add_sublayer(&filled(WHOLE, Color::WHITE));
    let (width, pixels) = draw_over_black(1.0, clip);
    let levels = intermediate_lumas(&pixels);
    assert!(levels.len() >= 12, "clip edge should be softly antialiased, got {} levels", levels.len());
    // Straight top edge (pixel row 20 is strictly inside [20, 108]) stays crisp with zero halo.
    assert_eq!(pixels[20 * width + 64][2], 255);
    assert_eq!(pixels[19 * width + 64][2], 0);
}

#[test]
fn rotated_and_anisotropically_scaled_shapes_have_smooth_edges() {
    // 45-degree rotated capsule (like ActivityIndicatorView spokes).
    let spoke = filled(rect(56.0, 44.0, 16.0, 40.0), Color::WHITE);
    spoke.set_corner_radius(8.0);
    spoke.set_corner_curve(CornerCurve::Continuous);
    spoke.set_transform(uiui_render::geometry::Affine::rotation(std::f64::consts::FRAC_PI_4));
    let (_, pixels) = draw_over_black(1.0, spoke);
    let levels = intermediate_lumas(&pixels);
    assert!(levels.len() >= 10, "rotated capsule needs smooth diagonal AA, got {} levels", levels.len());

    // Non-uniformly scaled rounded rect (like morphing menus or squishing knobs).
    let scaled = filled(rect(34.0, 34.0, 60.0, 60.0), Color::WHITE);
    scaled.set_corner_radius(24.0);
    scaled.set_corner_curve(CornerCurve::Continuous);
    scaled.set_transform(uiui_render::geometry::Affine::scale(1.35, 0.72));
    let (_, pixels) = draw_over_black(1.0, scaled);
    let levels = intermediate_lumas(&pixels);
    assert!(levels.len() >= 10, "anisotropically scaled shape needs smooth AA, got {} levels", levels.len());
}

#[test]
fn circular_glass_and_highlight_rim_are_smoothly_antialiased() {
    let frame = rect(24.0, 24.0, 80.0, 80.0);
    let inputs = GlassInputs {
        inner_refraction_amount: 0.0,
        face_fill: Color::WHITE,
        light_height: 1.0,
        light_offset: -1.0,
        light_angle: std::f64::consts::FRAC_PI_2,
        light_spread: 1.4,
        light_amount: 0.4,
        light_color_bias: -0.25,
        ..Default::default()
    };
    let (_, pixels) = draw_over_black(1.0, glass(frame, 40.0, inputs, 1.0));
    let levels = intermediate_lumas(&pixels);
    assert!(levels.len() >= 12, "circular glass edge should be smoothly antialiased, got {} levels", levels.len());

    // Specular 1px rim highlight over a circular SDF field.
    let element = SdfElementLayer::new();
    element.set_frame(frame);
    element.set_corner_radius(40.0);
    element.set_corner_curve(CornerCurve::Continuous);
    let light = SdfLayer::new();
    light.add_sublayer(&element);
    light.set_effect(SdfEffect::KeyFillHighlight(Highlight {
        color: Color::WHITE,
        height: 1.0,
        angle: 0.0,
        spread: 1.4,
        amount: 0.5,
        curvature: 0.75,
        diffuse_height_scale: 8.0,
        diffuse_amount_scale: 0.15,
        diffuse_spread_scale: 0.65,
    }));
    let (width, pixels) = draw_over_black(1.0, (*light).clone());
    // Sample peak rim brightness in a 3x3 neighborhood around the exact rim at 0..45 degrees.
    let mut peaks = Vec::new();
    for deg in (0..=45).step_by(5) {
        let rad = (deg as f64).to_radians();
        let cx = (64.0 + 39.5 * rad.sin() - 0.5).round() as isize;
        let cy = (64.0 - 39.5 * rad.cos() - 0.5).round() as isize;
        let mut best = 0u8;
        for dy in -1..=1 {
            for dx in -1..=1 {
                best = best.max(pixels[(cy + dy) as usize * width + (cx + dx) as usize][2]);
            }
        }
        peaks.push(best);
    }
    let min_peak = *peaks.iter().min().unwrap();
    assert!(min_peak > 90, "rim highlight dropped out along curved arc: {peaks:?}");
    assert!(peaks[0] > peaks[9], "directional key light should taper from 0 to 45 deg: {peaks:?}");
}

#[test]
fn gaussian_blurred_field_highlight_has_no_outer_corner_chamfer_artifact() {
    // Two elements with a large gaussian blur (as in liquid-morphing glass):
    // padding `field_input`'s texture area avoids clamped-border 45-degree chamfer highlights.
    let a = SdfElementLayer::new();
    a.set_frame(rect(36.0, 36.0, 40.0, 40.0));
    a.set_corner_radius(20.0);
    let b = SdfElementLayer::new();
    b.set_frame(rect(52.0, 52.0, 40.0, 40.0));
    b.set_corner_radius(20.0);
    let light = SdfLayer::new();
    light.set_smoothness(10.0);
    light.set_gaussian_radius(16.0);
    light.add_sublayer(&a);
    light.add_sublayer(&b);
    light.set_effect(SdfEffect::KeyFillHighlight(Highlight {
        color: Color::WHITE,
        height: 1.5,
        angle: 0.0,
        spread: 1.0,
        amount: 0.8,
        curvature: 0.75,
        diffuse_height_scale: 4.0,
        diffuse_amount_scale: 0.1,
        diffuse_spread_scale: 0.5,
    }));
    let (width, pixels) = draw_over_black(1.0, (*light).clone());
    // Outer corners far from both shapes must remain completely dark (no clamped-edge highlight).
    for (x, y) in [(10, 10), (118, 10), (10, 118), (118, 118)] {
        let luma = pixels[y * width + x][2];
        assert_eq!(luma, 0, "spurious blurred-field corner highlight at ({x}, {y}): {luma}");
    }
}

#[test]
fn text_layer_renders_crisp_hinted_inter_glyphs_at_1x_and_2x() {
    use std::borrow::Cow;
    use uiui_render::layer::{Contents, Glyph};

    let ttf: &'static [u8] = include_bytes!("../../uiui/fonts/Inter-SemiBold.ttf");
    for scale in [1.0f32, 2.0f32] {
        let mut cx = gpui::TestAppContext::builder()
            .with_text_system(gpui_platform::current_text_system())
            .with_renderer_factory(renderer)
            .build();
        cx.update(|cx| cx.text_system().add_fonts(vec![Cow::Borrowed(ttf)])).unwrap();
        let side = px(SIDE as f32);
        let painter: Painter = Rc::new(move |bounds, window| {
            quad(window, WHOLE, 0x1c1c1e);
            let mut font = gpui::font("Inter");
            font.weight = gpui::FontWeight::SEMIBOLD;
            let mut run = window.text_style().to_run("Dialog".len());
            run.font = font;
            let shaped = window.text_system().shape_line("Dialog".into(), px(17.0), &[run], None);
            let glyphs: Rc<[Glyph]> = shaped
                .runs
                .iter()
                .flat_map(|r| {
                    r.glyphs.iter().map(move |g| Glyph {
                        font: r.font_id,
                        id: g.id,
                        size: 17.0,
                        is_emoji: g.is_emoji,
                        origin: point(
                            20.0 + f64::from(f32::from(g.position.x)),
                            64.0 + f64::from(f32::from(g.position.y)),
                        ),
                    })
                })
                .collect();
            let text = Layer::new();
            text.set_frame(WHOLE);
            text.set_contents(Contents::Text { glyphs, color: Color::WHITE, fineness: 1 });
            paint(&text, bounds.origin, bounds, window);
        });
        let window = cx.open_headless_window(size(side, side), |_, cx| cx.new(|_| Canvas(painter))).unwrap();
        cx.platform().window(window.into()).unwrap().simulate_scale_factor_change(scale);
        cx.run_until_parked();
        let image = cx.capture_screenshot(window.into()).unwrap();
        let bright = image.pixels().iter().filter(|p| p[2] > 230).count();
        let aa = image.pixels().iter().filter(|p| p[2] > 40 && p[2] < 230).count();
        assert!(bright > 40, "scale {scale}: expected crisp solid glyph stems, got {bright} bright px");
        assert!(aa > 30, "scale {scale}: expected smooth glyph AA, got {aa} intermediate px");
    }
}

#[test]
fn layers_fade_with_their_element() {
    let root = filled(rect(0.0, 0.0, 64.0, 128.0), Color::WHITE);
    let picture = draw_with(move |bounds, window| paint(&root, bounds.origin, bounds, window), Faded);
    picture.assert(32, 64, 0x808080);
    picture.assert(96, 64, 0x000000);
}
