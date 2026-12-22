//! Draws layers with GPUI's real renderer and looks at the pixels.
#![cfg(target_os = "windows")]

use gpui::{
    AppContext as _, Bounds, Context, IntoElement, Pixels, Render, Styled as _, Window, canvas, fill, px, rgb, size,
};
use std::rc::Rc;
use uiui_render::color::{Color, ColorMatrix, rgba};
use uiui_render::filter::Filter;
use uiui_render::geometry::{Rect, point, rect};
use uiui_render::glass::GlassInputs;
use uiui_render::layer::{
    BackdropLayer, CompositingMode, CornerCurve, Highlight, Layer, PortalLayer, SdfEffect, SdfElementLayer, SdfLayer,
};
use uiui_render::paint;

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
    let mut cx = gpui::TestAppContext::builder()
        .with_text_system(gpui_platform::current_text_system())
        .with_renderer_factory(gpui_platform::current_headless_renderer)
        .build();
    let side = px(SIDE as f32);
    let painter: Painter = Rc::new(painter);
    let window = cx.open_headless_window(size(side, side), |_, cx| cx.new(|_| Canvas(painter))).unwrap();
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

/// The layers over GPUI's own red and green halves.
fn over_halves(root: Layer) -> Picture {
    draw(move |bounds, window| {
        quad(window, rect(0.0, 0.0, 64.0, 128.0), 0xff0000);
        quad(window, rect(64.0, 0.0, 64.0, 128.0), 0x00ff00);
        paint(&root, bounds, window);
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
        paint(&layer, bounds, window);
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
            paint(&layer, bounds, window);
            quad(window, rect(50.0, 50.0, 20.0, 20.0), 0xffffff);
            paint(&layer, bounds, window);
        });
    });
    picture.assert(10, 10, 0xff0000);
    picture.assert(30, 30, 0x4000bf);
    picture.assert(60, 60, 0x8080ff);
}

#[test]
fn nothing_is_drawn_outside_of_the_bounds() {
    let layer = filled(WHOLE, Color::WHITE);
    let picture = draw(move |_, window| {
        quad(window, WHOLE, 0xff0000);
        paint(&layer, Bounds::new(gpui::point(px(32.0), px(32.0)), size(px(32.0), px(32.0))), window);
    });
    picture.assert(31, 40, 0xff0000);
    picture.assert(32, 40, 0xffffff);
    picture.assert(63, 63, 0xffffff);
    picture.assert(64, 63, 0xff0000);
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
    layer.set_shadow(uiui_render::layer::Shadow {
        color: rgba(0.0, 0.0, 0.0, 1.0),
        opacity: 1.0,
        radius: 4.0,
        offset: point(0.0, 0.0),
        punches_out: true,
    });
    let picture = over_halves(layer);
    picture.assert(35, 35, 0xff0000);
    let red = |x: usize| picture.at(x, 35)[0];
    assert!(red(17) < red(14) && red(14) < red(10), "{} {} {}", red(17), red(14), red(10));
    // Half of the shadow at the edge itself.
    assert!((100..175).contains(&red(19)), "{}", red(19));
}
