//! Shows the port in a GPUI window, or draws frames of it into pictures.

mod buttons;
mod controls;
#[cfg(feature = "cost")]
mod cost;
mod counter;
mod dialogs;
mod menus;
mod more;
mod page;
#[cfg(feature = "picture")]
mod picture;
mod popovers;
mod scene;
mod sheets;
mod shell;
mod tabs;
#[cfg(all(test, feature = "picture", target_os = "windows"))]
mod tests;
mod title_bar;

use gpui::{App, AppContext as _, Bounds, TitlebarOptions, WindowBounds, WindowOptions, px, size};
use shell::Gallery;
use std::time::Duration;
use uiui::Theme;
use uiui::glass::Appearance;

/// What a mouse does in a picture, at a frame of a sixtieth of a second.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Act {
    Down,
    Right,
    Move,
    Up,
}

#[derive(Clone, Debug)]
#[cfg_attr(not(feature = "picture"), expect(dead_code))]
struct Step {
    frame: u32,
    act: Act,
    at: [f32; 2],
}

#[derive(Clone)]
struct Options {
    appearance: Appearance,
    page: String,
    /// Leaves the list of pages and the title bar out.
    bare: bool,
    font: Option<gpui::SharedString>,
    size: [f32; 2],
    /// How much of the top and the bottom presentations stay away from, as on UiUi's web page.
    safe: [f32; 2],
    /// Bitmap files for the tab bar to lie on, to compare it with UiUi's. `%` stands for the number of the tab.
    wallpaper: Option<String>,
    /// Closes the window after this long and prints how many frames it drew.
    seconds: Option<u64>,
    /// Where pictures go. `%` stands for the number of the frame.
    picture: Option<String>,
    scale: f32,
    steps: Vec<Step>,
    frames: Vec<u32>,
    /// Measures this many frames of each scene and prints what they cost.
    cost: Option<usize>,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            appearance: Appearance::Light,
            page: "Controls".into(),
            bare: false,
            font: None,
            size: [1024.0, 768.0],
            safe: [0.0; 2],
            wallpaper: None,
            seconds: None,
            picture: None,
            scale: 1.0,
            steps: Vec::new(),
            frames: vec![2],
            cost: None,
        }
    }
}

fn appearance(cx: &App) -> Appearance {
    cx.global::<Theme>().appearance.unwrap_or_default()
}

fn pair(text: &str) -> anyhow::Result<[f32; 2]> {
    let (x, y) = text.split_once(',').ok_or_else(|| anyhow::anyhow!("{text} has to be two numbers"))?;
    Ok([x.parse()?, y.parse()?])
}

/// Reads `<frame>:<down|right|move|up>:<x>,<y>`.
fn step(text: &str) -> anyhow::Result<Step> {
    let parts: Vec<_> = text.split(':').collect();
    let [frame, act, at] = parts[..] else { anyhow::bail!("{text} has to be <frame>:<act>:<x>,<y>") };
    let act = match act {
        "down" => Act::Down,
        "right" => Act::Right,
        "move" => Act::Move,
        "up" => Act::Up,
        _ => anyhow::bail!("unknown act {act}"),
    };
    Ok(Step { frame: frame.parse()?, act, at: pair(at)? })
}

fn options() -> anyhow::Result<Options> {
    let mut options = Options::default();
    let mut arguments = std::env::args().skip(1);
    while let Some(argument) = arguments.next() {
        let mut value = || arguments.next().ok_or_else(|| anyhow::anyhow!("{argument} needs a value"));
        match argument.as_str() {
            "--page" => options.page = value()?,
            "--bare" => options.bare = true,
            "--dark" => options.appearance = Appearance::Dark,
            "--font" => options.font = Some(value()?.into()),
            "--size" => options.size = pair(&value()?)?,
            "--safe" => options.safe = pair(&value()?)?,
            "--wallpaper" => options.wallpaper = Some(value()?),
            "--seconds" => options.seconds = Some(value()?.parse()?),
            "--picture" => options.picture = Some(value()?),
            "--scale" => options.scale = value()?.parse()?,
            "--do" => options.steps = value()?.split(' ').map(step).collect::<Result<_, _>>()?,
            "--frames" => options.frames = value()?.split(',').map(str::parse).collect::<Result<_, _>>()?,
            "--cost" => options.cost = Some(value()?.parse()?),
            _ => anyhow::bail!("unknown option {argument}"),
        }
    }
    anyhow::ensure!(Gallery::has_page(&options.page), "there is no page {}", options.page);
    Ok(options)
}

fn main() -> anyhow::Result<()> {
    let options = options()?;
    if let Some(_frames) = options.cost {
        #[cfg(feature = "cost")]
        return cost::measure(&options, _frames);
        #[cfg(not(feature = "cost"))]
        anyhow::bail!("build with `--features cost` to measure");
    }
    if options.picture.is_some() {
        #[cfg(feature = "picture")]
        return picture::draw(&options);
        #[cfg(not(feature = "picture"))]
        anyhow::bail!("build with `--features picture` for pictures");
    }
    let seconds = options.seconds;
    gpui_platform::application().run(move |cx: &mut App| {
        uiui::init(cx).expect("register bundled Inter");
        let bounds = Bounds::centered(None, size(px(options.size[0]), px(options.size[1])), cx);
        let mut place = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            window_min_size: Some(size(px(760.0), px(560.0))),
            titlebar: Some(TitlebarOptions { appears_transparent: true, ..Default::default() }),
            ..Default::default()
        };
        if seconds.is_some() {
            place.focus = false;
            place.inactive_frame_interval = None;
        }
        let opened = cx.open_window(place, move |window, cx| {
            window.set_window_title("UiUi for GPUI");
            cx.new(|cx| Gallery::new(&options, window, cx))
        });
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
            window.update(cx, |gallery, _, _| gallery.counter.start()).ok();
            cx.background_executor().timer(Duration::from_secs(seconds)).await;
            window.update(cx, |gallery, _, _| println!("{}", gallery.counter.result())).ok();
            cx.update(|cx| cx.quit());
        })
        .detach();
        cx.on_window_closed(|cx, _| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();
        if seconds.is_none() {
            cx.activate(true);
        }
    });
    Ok(())
}
