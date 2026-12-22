//! One piece of glass made of any number of shapes, from UiUi's GlassGroupView and GlassLayers.

use super::material::{Appearance, GlassMaterial, GlassVariant, highlight_vibrancy};
use std::cell::{Cell, RefCell};
use uiui_render::filter::Filter;
use uiui_render::geometry::{CornerRadii, Rect, point, size};
use uiui_render::layer::{BackdropLayer, CornerCurve, Layer, PortalLayer, SdfEffect, SdfElementLayer, SdfLayer};

/// Room around the shapes for refraction, light and shadow.
const MARGIN: f64 = 48.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GlassShape {
    pub rect: Rect,
    /// At most half of the shorter side is used.
    pub corner_radii: CornerRadii,
    pub corner_curve: CornerCurve,
}

impl GlassShape {
    pub fn new(rect: Rect, corner_radius: f64) -> Self {
        Self { rect, corner_radii: CornerRadii::all(corner_radius), corner_curve: CornerCurve::Continuous }
    }

    pub fn capsule(rect: Rect) -> Self {
        Self::new(rect, rect.size.shorter_side() / 2.0)
    }
}

/// Glass in the shape of its [`GlassShape`]s, which flow into each other when they come close.
/// Add [`GlassGroup::layer`] to a layer tree above what the glass shows.
pub struct GlassGroup {
    layer: Layer,
    contour: SdfLayer,
    container: Layer,
    elements: RefCell<Vec<SdfElementLayer>>,
    backdrop: BackdropLayer,
    highlight: Layer,
    highlight_contour: SdfLayer,
    highlight_portal: PortalLayer,
    shapes: RefCell<Vec<GlassShape>>,
    material: Cell<GlassMaterial>,
    display_scale: Cell<f64>,
}

impl GlassGroup {
    pub fn new(display_scale: f64) -> Self {
        let layer = Layer::new();
        let contour = SdfLayer::new();
        let container = Layer::new();
        contour.set_draws_in_parent(false);
        contour.add_sublayer(&container);
        layer.add_sublayer(&contour);

        let backdrop = BackdropLayer::new();
        layer.add_sublayer(&backdrop);

        // The highlight reads the shapes through a portal, so both always show the same ones.
        let highlight = Layer::new();
        let highlight_contour = SdfLayer::new();
        let highlight_portal = PortalLayer::new();
        highlight_portal.set_source(Some(&container));
        highlight_contour.add_sublayer(&highlight_portal);
        highlight.add_sublayer(&highlight_contour);
        highlight.set_filters(vec![Filter::VibrantColorMatrix {
            matrix: highlight_vibrancy(),
            clamp_limit: 1.0,
            preserves_hue: false,
        }]);
        layer.add_sublayer(&highlight);

        let material = GlassMaterial::resolve(GlassVariant::Regular, size(0.0, 0.0), Appearance::Light, display_scale);
        let group = Self {
            layer,
            contour,
            container,
            elements: RefCell::default(),
            backdrop,
            highlight,
            highlight_contour,
            highlight_portal,
            shapes: RefCell::default(),
            material: Cell::new(material),
            display_scale: Cell::new(display_scale),
        };
        group.apply_material();
        group.update_geometry();
        group
    }

    pub fn layer(&self) -> &Layer {
        &self.layer
    }

    /// Shapes in the points of the group's layer. Empty ones are left out.
    pub fn set_shapes(&self, shapes: impl IntoIterator<Item = GlassShape>) {
        let shapes: Vec<_> = shapes.into_iter().filter(|shape| !shape.rect.is_empty()).collect();
        if *self.shapes.borrow() != shapes {
            *self.shapes.borrow_mut() = shapes;
            self.update_geometry();
        }
    }

    pub fn material(&self) -> GlassMaterial {
        self.material.get()
    }

    pub fn set_material(&self, material: GlassMaterial) {
        if self.material.get() != material {
            self.material.set(material);
            self.apply_material();
            self.update_geometry();
        }
    }

    pub fn set_display_scale(&self, scale: f64) {
        if self.display_scale.get() != scale {
            self.display_scale.set(scale);
            self.backdrop.set_scale(self.material.get().backdrop_scale(scale));
        }
    }

    /// How far shapes that touch flow into each other, in points.
    pub fn set_smoothness(&self, smoothness: f64) {
        self.contour.set_smoothness(smoothness);
        self.highlight_contour.set_smoothness(smoothness);
    }

    /// Softens the whole outline, so shapes that move apart melt.
    pub fn set_gaussian_radius(&self, radius: f64) {
        self.contour.set_gaussian_radius(radius);
        self.highlight_contour.set_gaussian_radius(radius);
    }

    fn apply_material(&self) {
        let material = self.material.get();
        self.backdrop.set_filters(vec![Filter::GlassBackground {
            inputs: Box::new(material.inputs()),
            shape: self.contour.clone(),
        }]);
        self.backdrop.set_scale(material.backdrop_scale(self.display_scale.get()));
        self.highlight_contour.set_effect(SdfEffect::KeyFillHighlight(material.highlight()));
    }

    fn update_geometry(&self) {
        let shapes = self.shapes.borrow();
        self.backdrop.set_hidden(shapes.is_empty());
        self.highlight.set_hidden(shapes.is_empty());
        let Some(bounds) = shapes.iter().map(|shape| shape.rect).reduce(Rect::union) else { return };
        let extent = bounds.outset(MARGIN);
        let inner = Rect::from_size(extent.size);

        // Both have the bounds of what they show, in the points of the group.
        for (layer, area) in [(&*self.backdrop, bounds), (&self.highlight, extent)] {
            layer.set_bounds(area);
            layer.set_position(area.center());
        }
        self.backdrop.set_margin(self.material.get().backdrop_margin());

        self.contour.set_frame(extent);
        self.container.set_frame(inner);
        self.highlight_contour.set_frame(extent);
        self.highlight_portal.set_frame(inner);

        let mut elements = self.elements.borrow_mut();
        while elements.len() > shapes.len()
            && let Some(unused) = elements.pop()
        {
            unused.remove_from_superlayer();
        }
        while elements.len() < shapes.len() {
            let element = SdfElementLayer::new();
            self.container.add_sublayer(&element);
            elements.push(element);
        }
        for (element, shape) in elements.iter().zip(shapes.iter()) {
            let most = shape.rect.size.shorter_side() / 2.0;
            element.set_frame(shape.rect.offset(point(-extent.origin.x, -extent.origin.y)));
            element.set_corner_radii(shape.corner_radii.map(|radius| radius.clamp(0.0, most)));
            element.set_corner_curve(shape.corner_curve);
            element.set_ovalization(self.material.get().ovalization);
        }
    }
}
