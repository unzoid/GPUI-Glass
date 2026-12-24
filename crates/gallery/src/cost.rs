//! Measures what frames cost, without a window: `--cost <frames>`.

use crate::picture::Stage;
use crate::{Act, Options, scene};
use gpui::{AppContext as _, Context, IntoElement, Render, TestAppContext, Window, canvas, prelude::*, px, size};
use std::time::{Duration, Instant};
use uiui::geometry::{rect, size as extent};
use uiui::glass::{Appearance, GlassGroup, GlassMaterial, GlassShape, GlassVariant};

/// Pieces of glass over moving content. Each is painted for itself, as controls are.
struct Pieces {
    groups: Vec<GlassGroup>,
    side: [f64; 2],
    apart: f64,
    frame: u32,
}

impl Pieces {
    fn new(count: usize, side: [f64; 2], apart: f64) -> Self {
        Self { groups: (0..count).map(|_| GlassGroup::new(1.0)).collect(), side, apart, frame: 0 }
    }
}

impl Render for Pieces {
    fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        self.frame += 1;
        let scale = f64::from(window.scale_factor());
        let [width, height] = self.side;
        let material = GlassMaterial::resolve(GlassVariant::Regular, extent(width, height), Appearance::Light, scale);
        let columns = ((f64::from(f32::from(window.viewport_size().width)) - 40.0) / (width + self.apart)) as usize;
        for (index, group) in self.groups.iter().enumerate() {
            let at = |line: usize, side: f64| 40.0 + line as f64 * (side + self.apart);
            let frame = rect(at(index % columns, width), at(index / columns, height), width, height);
            group.set_shapes([GlassShape::new(frame, height.min(68.0) / 2.0)]);
            group.set_display_scale(scale);
            group.set_material(material);
        }
        let layers: Vec<_> = self.groups.iter().map(|group| group.layer().clone()).collect();
        let time = self.frame as f32 / 60.0;
        canvas(
            |_, _, _| {},
            move |bounds, (), window, _| {
                scene::background(bounds, time, false, window);
                for layer in &layers {
                    uiui::paint(layer, bounds.origin, bounds, window);
                }
            },
        )
        .size_full()
    }
}

/// One thing to measure. It draws a frame when it is told to.
struct Subject {
    name: String,
    cx: TestAppContext,
    window: gpui::AnyWindowHandle,
    /// Microseconds, one per frame.
    gpu: Vec<f64>,
    cpu: Vec<f64>,
    shaded: u64,
}

impl Subject {
    fn pieces(name: &str, options: &Options, count: usize, side: [f64; 2], apart: f64) -> anyhow::Result<Self> {
        let cx = TestAppContext::builder()
            .with_text_system(gpui_platform::current_text_system())
            .with_renderer_factory(gpui_platform::current_headless_renderer)
            .build();
        cx.update(uiui::init)?;
        let whole = size(px(options.size[0]), px(options.size[1]));
        let window = cx.open_headless_window(whole, |_, cx| cx.new(|_| Pieces::new(count, side, apart)))?;
        gpui::VisualTestContext::from_window(window.into(), &cx).simulate_scale_factor_change(options.scale);
        Ok(Self::new(name, cx, window.into()))
    }

    /// A page of the gallery, `after` frames past a click.
    fn page(name: &str, options: &Options, page: &str, click: Option<[f32; 2]>, after: u32) -> anyhow::Result<Self> {
        let mut stage = Stage::new(&Options { page: page.into(), ..options.clone() })?;
        for _ in 0..4 {
            stage.frame();
        }
        if let Some(at) = click {
            stage.act(Act::Down, at, false);
            stage.frame();
            stage.act(Act::Up, at, true);
        }
        for _ in 0..after {
            stage.frame();
        }
        let Stage { cx, window, .. } = stage;
        Ok(Self::new(name, cx, window.into()))
    }

    fn new(name: &str, cx: TestAppContext, window: gpui::AnyWindowHandle) -> Self {
        Self { name: name.into(), cx, window, gpu: Vec::new(), cpu: Vec::new(), shaded: 0 }
    }

    /// Draws frames as fast as the graphics card takes them.
    fn run(&mut self, frames: usize, counts: bool) -> anyhow::Result<()> {
        let window = self.cx.platform().window(self.window).ok_or_else(|| anyhow::anyhow!("the window is gone"))?;
        window.take_gpu_stats()?;
        for _ in 0..frames {
            self.cx.executor().advance_clock(Duration::from_secs_f64(1.0 / 480.0));
            self.cx.update_window(self.window, |_, window, _| window.refresh())?;
            let start = Instant::now();
            self.cx.run_until_parked_with_frame();
            if counts {
                self.cpu.push(start.elapsed().as_secs_f64() * 1e6);
            }
        }
        let stats = window.take_gpu_stats()?;
        anyhow::ensure!(
            stats.fragment_shader_invocations.len() == frames,
            "{} drew {} frames",
            self.name,
            stats.fragment_shader_invocations.len()
        );
        if counts {
            self.gpu.extend(stats.frame_times.iter().map(|time| time.as_secs_f64() * 1e6));
            self.shaded = stats.fragment_shader_invocations.last().copied().unwrap_or(0);
        }
        Ok(())
    }

    fn close(mut self) -> anyhow::Result<()> {
        self.cx.update_window(self.window, |_, window, _| window.remove_window())?;
        self.cx.run_until_parked();
        Ok(())
    }
}

fn part(values: &mut [f64], part: f64) -> f64 {
    values.sort_by(f64::total_cmp);
    values.get(((values.len().max(1) - 1) as f64 * part) as usize).copied().unwrap_or(f64::NAN)
}

/// Prints one line per subject, times in microseconds.
pub fn measure(options: &Options, frames: usize) -> anyhow::Result<()> {
    const ROUNDS: usize = 9;
    let mut subjects = vec![Subject::pieces("no glass", options, 0, [52.0; 2], 60.0)?];
    for count in [1, 5, 10, 20] {
        subjects.push(Subject::pieces(&format!("{count} buttons"), options, count, [52.0; 2], 60.0)?);
    }
    subjects.push(Subject::pieces("10 buttons, close", options, 10, [52.0; 2], 8.0)?);
    for count in [1, 5, 10] {
        subjects.push(Subject::pieces(&format!("{count} cards"), options, count, [320.0, 180.0], 60.0)?);
    }
    let page = |name: &str, page: &str, click, after| Subject::page(name, options, page, click, after);
    subjects.push(page("page Controls", "Controls", None, 0)?);
    subjects.push(page("page Buttons", "Buttons", None, 0)?);
    subjects.push(page("page Navigation", "Navigation", None, 0)?);
    subjects.push(page("page Tab Bar", "Tab Bar", None, 0)?);
    subjects.push(page("page Liquid Glass", "Liquid Glass", None, 0)?);
    for subject in &mut subjects {
        subject.run(60, false)?;
    }
    for _ in 0..ROUNDS {
        for subject in &mut subjects {
            subject.run(5, false)?;
            subject.run(frames, true)?;
        }
    }
    // What opens is measured while it moves, for the first quarter of a second after the click.
    const MOVING: usize = 120;
    let bare = Options { bare: true, ..options.clone() };
    let [width, _] = options.size;
    let mut moving = Vec::new();
    for (name, options, page, at) in [
        ("morph opening", &bare, "Morph", [width / 2.0, 292.0]),
        ("menu opening", options, "Navigation", [width - 42.0, 54.0]),
    ] {
        let mut all: Option<Subject> = None;
        for _ in 0..ROUNDS {
            let mut subject = Subject::page(name, options, page, Some(at), 1)?;
            subject.run(MOVING, true)?;
            match &mut all {
                Some(all) => {
                    all.gpu.append(&mut subject.gpu);
                    all.cpu.append(&mut subject.cpu);
                    subject.close()?;
                }
                None => all = Some(subject),
            }
        }
        moving.extend(all);
    }
    println!("subject\tgpu median\tgpu low round\tgpu high round\tgpu 99%\tcpu median\tcpu 99%\tshaded pixels\tframes");
    let still = subjects.into_iter().map(|subject| (subject, frames));
    for (subject, frames) in still.chain(moving.into_iter().map(|subject| (subject, MOVING))) {
        let rounds = subject.gpu.chunks(frames).map(|round| part(&mut round.to_vec(), 0.5));
        let (low, high) = rounds.fold((f64::MAX, 0.0f64), |(low, high), v| (low.min(v), high.max(v)));
        println!(
            "{}\t{:.1}\t{low:.1}\t{high:.1}\t{:.1}\t{:.1}\t{:.1}\t{}\t{}",
            subject.name,
            part(&mut subject.gpu.clone(), 0.5),
            part(&mut subject.gpu.clone(), 0.99),
            part(&mut subject.cpu.clone(), 0.5),
            part(&mut subject.cpu.clone(), 0.99),
            subject.shaded,
            subject.gpu.len(),
        );
        subject.close()?;
    }
    Ok(())
}
