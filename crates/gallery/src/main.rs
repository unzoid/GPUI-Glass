//! Shows the port in a GPUI window, or draws one frame of it into a picture.

mod scene;

use crate::scene::GlassScene;
use gpui::{App, AppContext as _, Bounds, WindowBounds, WindowOptions, px, size};
use std::time::Duration;
use uiui::glass::Appearance;

const WIDTH: f32 = 1100.0;
const HEIGHT: f32 = 760.0;

#[derive(Default)]
struct Options {
    appearance: Appearance,
    /// Closes the window after this long and prints how many frames it drew.
    seconds: Option<u64>,
    picture: Option<String>,
    scale: Option<f32>,
}

fn options() -> anyhow::Result<Options> {
    let mut options = Options::default();
    let mut arguments = std::env::args().skip(1);
    while let Some(argument) = arguments.next() {
        let mut value = || arguments.next().ok_or_else(|| anyhow::anyhow!("{argument} needs a value"));
        match argument.as_str() {
            "--dark" => options.appearance = Appearance::Dark,
            "--seconds" => options.seconds = Some(value()?.parse()?),
            "--picture" => options.picture = Some(value()?),
            "--scale" => options.scale = Some(value()?.parse()?),
            _ => anyhow::bail!("unknown option {argument}"),
        }
    }
    Ok(options)
}

fn main() -> anyhow::Result<()> {
    let options = options()?;
    if let Some(path) = &options.picture {
        return picture(path, &options);
    }
    let Options { appearance, seconds, .. } = options;
    gpui_platform::application().run(move |cx: &mut App| {
        let bounds = Bounds::centered(None, size(px(WIDTH), px(HEIGHT)), cx);
        let options = WindowOptions { window_bounds: Some(WindowBounds::Windowed(bounds)), ..Default::default() };
        let opened = cx.open_window(options, move |_, cx| cx.new(|_| GlassScene::new(appearance)));
        cx.spawn(async move |cx| {
            let window = match opened.await {
                Ok(window) => window,
                Err(error) => {
                    eprintln!("no window: {error:#}");
                    return cx.update(|cx| cx.quit());
                }
            };
            let Some(seconds) = seconds else { return };
            // The first second is left out: shaders are created in it.
            cx.background_executor().timer(Duration::from_secs(1)).await;
            window.update(cx, |scene, _, _| scene.start_counting()).ok();
            cx.background_executor().timer(Duration::from_secs(seconds)).await;
            window.update(cx, |scene, _, _| println!("{}", scene.counted())).ok();
            cx.update(|cx| cx.quit());
        })
        .detach();
        cx.on_window_closed(|cx, _| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();
        cx.activate(true);
    });
    Ok(())
}

#[cfg(not(feature = "picture"))]
fn picture(_: &str, _: &Options) -> anyhow::Result<()> {
    anyhow::bail!("build with `--features picture` for pictures")
}

#[cfg(feature = "picture")]
fn picture(path: &str, options: &Options) -> anyhow::Result<()> {
    let mut cx = gpui::TestAppContext::builder()
        .with_text_system(gpui_platform::current_text_system())
        .with_renderer_factory(gpui_platform::current_headless_renderer)
        .build();
    let appearance = options.appearance;
    let window =
        cx.open_headless_window(size(px(WIDTH), px(HEIGHT)), |_, cx| cx.new(|_| GlassScene::still(appearance)))?;
    if let Some(scale) = options.scale {
        cx.platform()
            .window(window.into())
            .ok_or_else(|| anyhow::anyhow!("the window is gone"))?
            .simulate_scale_factor_change(scale);
    }
    cx.run_until_parked();
    let image = cx.capture_screenshot(window.into())?;
    std::fs::write(path, bitmap(image.size(), image.pixels()))?;
    Ok(())
}

/// A Windows bitmap file, top row first.
#[cfg(feature = "picture")]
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
