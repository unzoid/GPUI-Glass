//! Draws the gallery without a window, with a clock that only moves from frame to frame.

use crate::shell::Gallery;
use crate::{Act, Options};
use gpui::{AppContext as _, MouseButton, TestBackgroundExecutorExt as _, px, size};
use std::time::Duration;

pub struct Stage {
    pub cx: gpui::TestAppContext,
    pub window: gpui::WindowHandle<Gallery>,
    pub view: gpui::VisualTestContext,
}

impl Stage {
    pub fn new(options: &Options) -> anyhow::Result<Self> {
        let cx = gpui::TestAppContext::builder()
            .with_text_system(gpui_platform::current_text_system())
            .with_renderer_factory(gpui_platform::current_headless_renderer)
            .build();
        cx.update(uiui::init)?;
        let own = options.clone();
        let extent = size(px(options.size[0]), px(options.size[1]));
        let window = cx.open_headless_window(extent, |window, cx| cx.new(|cx| Gallery::new(&own, window, cx)))?;
        let view = gpui::VisualTestContext::from_window(window.into(), &cx);
        view.simulate_scale_factor_change(options.scale);
        Ok(Self { cx, window, view })
    }

    pub fn act(&mut self, act: Act, [x, y]: [f32; 2], held: bool) {
        let (at, plain) = (gpui::point(px(x), px(y)), gpui::Modifiers::default());
        match act {
            Act::Down | Act::Right => {
                let button = if act == Act::Down { MouseButton::Left } else { MouseButton::Right };
                self.view.simulate_mouse_move(at, None, plain);
                self.view.simulate_mouse_down(at, button, plain);
                if act == Act::Right {
                    self.view.simulate_mouse_up(at, button, plain);
                }
            }
            Act::Move => self.view.simulate_mouse_move(at, held.then_some(MouseButton::Left), plain),
            Act::Up => self.view.simulate_mouse_up(at, MouseButton::Left, plain),
        }
    }

    pub fn frame(&mut self) {
        self.view.executor().advance_clock(Duration::from_secs_f64(1.0 / 60.0));
        self.view.run_until_parked_with_frame();
    }

    pub fn picture(&mut self) -> anyhow::Result<gpui::BgraImage> {
        self.cx.capture_screenshot(self.window.into())
    }
}

/// Draws the frames that are asked for, after what the mouse does in them.
pub fn draw(options: &Options) -> anyhow::Result<()> {
    let path = options.picture.as_deref().unwrap_or("%.bmp");
    let mut stage = Stage::new(options)?;
    let mut held = false;
    for frame in 0..=options.frames.iter().copied().max().unwrap_or(0) {
        for step in options.steps.iter().filter(|step| step.frame == frame) {
            stage.act(step.act, step.at, held);
            held = match step.act {
                Act::Down => true,
                Act::Up => false,
                _ => held,
            };
        }
        stage.frame();
        if options.frames.contains(&frame) {
            let image = stage.picture()?;
            std::fs::write(path.replace('%', &format!("{frame:03}")), bitmap(image.size(), image.pixels()))?;
        }
    }
    let Stage { cx, mut view, .. } = stage;
    view.update(|window, _| window.remove_window());
    cx.run_until_parked();
    Ok(())
}

/// A Windows bitmap file, top row first.
fn bitmap(size: gpui::Size<gpui::DevicePixels>, pixels: &[[u8; 4]]) -> Vec<u8> {
    const HEADERS: u32 = 54;
    let bytes = 4 * pixels.len() as u32;
    let mut file = Vec::with_capacity((HEADERS + bytes) as usize);
    file.extend(b"BM");
    for word in [HEADERS + bytes, 0, HEADERS, 40, size.width.0 as u32, (-size.height.0) as u32, 1 | 32 << 16] {
        file.extend(word.to_le_bytes());
    }
    file.extend([0; 24]);
    file.extend(pixels.iter().flatten());
    file
}
