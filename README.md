# GPUI Glass

Liquid glass and the controls made of it, for Zed's [GPUI](https://github.com/zed-industries/gpui) in Rust. It began as a port of [UiUi](https://github.com/ktiays/UiUi) by ktiays, which is written in C++.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/preview-dark.webp">
  <img alt="The gallery, with pieces of glass over colorful cards" src="docs/images/preview-light.webp">
</picture>

The controls are GPUI entities, and the glass is drawn inside GPUI's own renderer, by Direct3D 11 on Windows and by wgpu on macOS and Linux. It is made and tested on Windows. For macOS and Linux it has only been compiled, and the wgpu glass has been compared with the Direct3D glass on Windows.

## Components

### Liquid glass

Glass bends, blurs and lights up what is behind it, and pieces that come close flow into each other. `GlassPanel` puts it below any view.

| Light | Dark |
| --- | --- |
| ![Liquid glass in light mode](docs/images/liquid-glass-light.webp) | ![Liquid glass in dark mode](docs/images/liquid-glass-dark.webp) |

### Buttons

`GlassButton` has a title, a symbol or both. In a `GlassButtonGroup` the glass of a pressed button flows into its neighbors.

| Light | Dark |
| --- | --- |
| ![Buttons in light mode](docs/images/buttons-light.webp) | ![Buttons in dark mode](docs/images/buttons-dark.webp) |

### Morph

`GlassMorph` keeps its buttons inside the first one until that is pressed.

| Light | Dark |
| --- | --- |
| ![Morph in light mode](docs/images/morph-light.webp) | ![Morph in dark mode](docs/images/morph-dark.webp) |

![Morph in motion](docs/images/morph-film.webp)

### Segmented control

`SegmentedControl` comes on glass and plain, with words or symbols.

| Light | Dark |
| --- | --- |
| ![Segmented control in light mode](docs/images/segmented-control-light.webp) | ![Segmented control in dark mode](docs/images/segmented-control-dark.webp) |

### Glass tabs

`GlassTabs` are words with a lens that can be dragged from one to another.

| Light | Dark |
| --- | --- |
| ![Glass tabs in light mode](docs/images/glass-tabs-light.webp) | ![Glass tabs in dark mode](docs/images/glass-tabs-dark.webp) |

### Tab bar

`TabBar` folds into a circle with the chosen symbol.

| Light | Dark |
| --- | --- |
| ![Tab bar in light mode](docs/images/tab-bar-light.webp) | ![Tab bar in dark mode](docs/images/tab-bar-dark.webp) |
| ![Tab bar in light mode](docs/images/tab-bar-minimized-light.webp) | ![Tab bar in dark mode](docs/images/tab-bar-minimized-dark.webp) |

### Select

`Select` opens its options out of its own glass.

| Light | Dark |
| --- | --- |
| ![Select in light mode](docs/images/select-light.webp) | ![Select in dark mode](docs/images/select-dark.webp) |

### Text field

`TextField` is plain, on glass or bare, and can hide what is typed.

| Light | Dark |
| --- | --- |
| ![Text field in light mode](docs/images/text-field-light.webp) | ![Text field in dark mode](docs/images/text-field-dark.webp) |

### Switch, slider, progress and spinner

`Switch`, `Slider`, `ProgressView` and `ActivityIndicatorView`.

| Light | Dark |
| --- | --- |
| ![Switch, slider, progress and spinner in light mode](docs/images/controls-light.webp) | ![Switch, slider, progress and spinner in dark mode](docs/images/controls-dark.webp) |

### Menu

A `Menu` grows out of its button. It has sections, submenus, rows of icons, and checked, destructive and disabled items.

| Light | Dark |
| --- | --- |
| ![Menu in light mode](docs/images/menu-light.webp) | ![Menu in dark mode](docs/images/menu-dark.webp) |

![Menu in motion](docs/images/menu-film.webp)

### Popover

A `Popover` holds any GPUI view. It grows out of a button or points at one with an arrow.

| Light | Dark |
| --- | --- |
| ![Popover in light mode](docs/images/popover-light.webp) | ![Popover in dark mode](docs/images/popover-dark.webp) |

### Dialog

A `Dialog` has a title, a message and its actions.

| Light | Dark |
| --- | --- |
| ![Dialog in light mode](docs/images/dialog-light.webp) | ![Dialog in dark mode](docs/images/dialog-dark.webp) |

### Sheet

A `Sheet` rests at the heights you give it, and can be dragged, flicked and sent away.

| Light | Dark |
| --- | --- |
| ![Sheet in light mode](docs/images/sheet-light.webp) | ![Sheet in dark mode](docs/images/sheet-dark.webp) |

### Tray

A `Tray` is for a short flow. It is always as high as what is on it.

| Light | Dark |
| --- | --- |
| ![Tray in light mode](docs/images/tray-light.webp) | ![Tray in dark mode](docs/images/tray-dark.webp) |

![Tray in motion](docs/images/tray-film.webp)

### Motion

`flow`, `morph` and `Mark` move what changes on a page of your own.

| Light | Dark |
| --- | --- |
| ![Motion in light mode](docs/images/motion-light.webp) | ![Motion in dark mode](docs/images/motion-dark.webp) |

![Motion in motion](docs/images/motion-film.webp)

### Symbols

All of them are drawn for this library.

| Light | Dark |
| --- | --- |
| ![Symbols in light mode](docs/images/symbols-light.webp) | ![Symbols in dark mode](docs/images/symbols-dark.webp) |

## Run the gallery

You need the Rust toolchain named in `rust-toolchain.toml`, the MSVC C++ build tools and the Windows SDK.

```powershell
cargo run --locked --release -p gallery
cargo run --locked --release -p gallery -- --dark --page Popover
```

The sidebar lists sixteen pages, from Controls to Liquid Glass. The button at the top of the sidebar changes the tint. The switch at the bottom changes between light and dark.

| Option | What it does |
| --- | --- |
| `--page <name>` | Opens a page |
| `--dark` | Starts in dark mode |
| `--bare` | Leaves the sidebar out |
| `--font <family>` | Uses another font than Inter |
| `--size <w,h>` | Sets the size of the window, `1024,768` without it |
| `--safe <top,bottom>` | Keeps presentations away from the top and the bottom |
| `--wallpaper <file>` | Puts a bitmap behind the tab bar. `%` stands for the number of the tab |
| `--seconds <n>` | Closes the window after a while and prints its frame rate |

## Use the controls

The crate is called `uiui`, as it began as a port. It needs the GPUI in this repository, so take all three from here.

```toml
[dependencies]
gpui = { git = "https://github.com/unzoid/GPUI-Glass", default-features = false }
gpui_platform = { git = "https://github.com/unzoid/GPUI-Glass", default-features = false, features = ["font-kit", "macos-wgpu", "wayland", "x11"] }
uiui = { git = "https://github.com/unzoid/GPUI-Glass" }
```

[hello.rs](crates/gallery/examples/hello.rs) is a whole program with a glass button and its menu. Run it with `cargo run --locked -p gallery --example hello`.

1. Call `uiui::init(cx)` before you open a window. It registers Inter and draws text in shades of gray.
2. Set `.font(gpui::font(uiui::INTER))` on the root element.
3. Put one `PresentationHost` last in a root element that is `relative()` and fills the window.
4. Set the global `Theme` to choose an appearance and a tint. Without one the controls follow the system and are blue.

| Entity | Event |
| --- | --- |
| `Slider` | `ValueChanged<f64>` |
| `Switch` | `ValueChanged<bool>` |
| `SegmentedControl` | `ValueChanged<usize>` |
| `TabBar`, `GlassTabs` | `ValueChanged<usize>` |
| `Select` | `ValueChanged<SharedString>`, the id of the option |
| `GlassButton` | `GlassButtonEvent::Pressed`, or `MenuWanted` after `opens_menu()` |
| `GlassButtonGroup` | None. Its buttons have their own |
| `GlassMorph` | `ValueChanged<bool>` when it opens or closes |
| `TextField` | `TextFieldEvent::Changed`, `Submitted` or `Cancelled` |
| `ProgressView`, `ActivityIndicatorView`, `GlassPanel` | None |
| `PresentationHost` | `PresentationResult::Action(id)` or `Cancelled` |

Controls emit events for what people do. Changes your program makes are silent.

A `GlassButton` has a title, a symbol or both, comes in three sizes, and is filled with the tint after `prominent()`. In a `GlassButtonGroup` the glass of a pressed button flows into its neighbors. A `GlassMorph` keeps its buttons inside the first one until that is pressed. `TabBar::set_minimized` folds a tab bar into a circle with the selected symbol, and a press on the circle unfolds it.

Tab moves between controls, and a ring in the tint shows which one has the focus. The ring stays until the next click, and what is scrolled out of sight comes into view. GPUI itself hides it as soon as the mouse moves, so `vendor/gpui` is changed there.

The host presents five things.

| Method | What it takes |
| --- | --- |
| `present_menu` | A `Menu` of sections, with checked, destructive and disabled items, submenus, rows of icons and notes to read |
| `present_popover` | A `Popover` around any GPUI view |
| `present_dialog` | A `Dialog` with a title, a message and its actions. With a `width` it is laid out like a page |
| `present_sheet` | A `Sheet` around any GPUI view, with detents or a size of its own. `Sheet::zoom` lets it grow out of a card and go back into it |
| `present_tray` | A `Tray` around any GPUI view, for a short flow. It grows out of a button, follows the size of its content and goes back |

Menus and popovers grow out of a source, and a popover covers it. `Popover::beside(side, align)` leaves the source where it is and points an arrow at it. If that side has no room, the popover opens on the opposite one. `update_popover` moves an open one. The source is a `GlassButton`, whose glass becomes theirs, or a point in the window. `dismiss` closes whatever is open. The host tells what was chosen as something begins to close, so that the page can change along with it.

What changes in a page of your own moves with these.

| Function | What it does |
| --- | --- |
| `flow::flow(id)` | Lays out its items like a `div`. New ones fade in, gone ones fade out, the others glide to their place and the size follows. `way` lets them slide, `dissolves` turns one the user took away into dust, and `turns_with` is for lists that scroll |
| `letters::morph(id, text)` | One line of text. Letters both lines have stay, the others fade, and digits roll |
| `mark::Mark` | What lies behind the chosen one of several, and glides to the next |

## Test it

```powershell
cargo test --locked --workspace --features gallery/picture
```

The gallery can also draw frames into bitmaps without a window. Its clock then moves a sixtieth of a second per frame, so the same command always draws the same frames.

```powershell
cargo run --locked --release -p gallery --features picture -- --page Navigation --dark --picture "target/menu-%.bmp" --do "4:down:982,54 8:up:982,54" --frames 12,16,20,60
```

`--do` takes steps of `<frame>:<down|right|move|up>:<x>,<y>`. `--frames` lists the frames to keep, and `--scale 2` draws them at twice the resolution. [capture.mjs](tools/reference/capture.mjs) steps UiUi's web gallery the same way, which gives you frames to compare with. [pictures.py](tools/pictures.py) draws the pictures on this page.

## Speed

A window draws once per refresh of the fastest display it is shown on, and only when something changes. Glass that lies apart is copied, blurred and drawn together. That spares the graphics card a pause for every piece. Glass that overlaps, or lies so close that one piece bends the other, still goes one after the other, because the upper one shows the lower one.

Shapes with round corners that cover a large part of the window are drawn in two parts. Only the part near the edge computes corners and clips. Opening a sheet out of a card on a page full of pictures took 2.3 ms of graphics time per frame at 2368 × 1332 before that, and takes 1.2 ms now. A 480 Hz display leaves 2.1 ms.

`vendor/gpui` is changed for how often a window draws and for drawing glass together. Its frame clock waits for the display instead of the compositor, and a render pass can take the passes that follow it along. An image that turns by itself can speed up and slow down, turns about its own middle, and may go on with reduced motion. A hover style shows at once on elements without an id as well, where it was not seen until something else drew the window. Colors and opacity fade when the mouse comes and goes, on elements with an id. `.fades()` lets them follow every other change too.

The picture of a window also lies above its child windows now, so that a film can play in one below the controls. Glass reads that film too when a program hands its picture over with `uiui::set_below`. Glass over a film or photo has a brighter and more colorful edge, as on macOS.

`gpui::set_right_to_left(true)` mirrors the layout of every window for languages such as Arabic. `.physical()` keeps the left and right of one element, `gpui::left_to_right` keeps those of a whole part. Lines of Arabic and Hebrew wrap from their right end. Upstream they wrap from the left, which puts the end of a sentence first. Korean wraps between words, and so does Thai, as far as a small model finds them.

This command draws glass and whole pages without a window and prints how many microseconds each frame takes on the graphics card and on the processor.

```powershell
cargo run --locked --release -p gallery --features cost -- --cost 20 --size 1400,900
```

| Microseconds on an RTX 3060 Ti | One by one | Together |
| --- | --- | --- |
| 1 button | 93 | 94 |
| 10 buttons | 580 | 176 |
| 20 buttons | 1125 | 295 |
| 10 cards of 320 × 180 | 1320 | 1136 |
| The page "Liquid Glass" | 1028 | 733 |

## Differences from UiUi

* The edges of glass are smoother. UiUi computes the bend and the light once per pixel, this port four times.
* The segmented control made of glass, the select, the button group, the morph, the folded tab bar and the arrow of a popover are this port's own designs.
* The symbols are drawn for this port. SF Symbols may only be used on Apple's platforms.
* A submenu that has no room below moves up until it fits, as on a Mac. In UiUi the window cuts it off.
* A sheet in dark mode has the elevated background from UiUi's color table. UiUi itself never applies it.
* While a menu closes, UiUi shows a neighboring button's title above the glass for about two frames. Here it stays below.
* Multitouch and haptics are missing. Nobody has tested the controls with a screen reader.

## Licenses

This library is under the [MIT license](LICENSE). UiUi and its renderer IPR are under it as well, see [LICENSE-UiUi](LICENSE-UiUi) and [IPR's license](crates/uiui_shaders/wgsl/ipr/LICENSE). Inter is under the [SIL Open Font License](crates/uiui/fonts/LICENSE.txt). [unhint.py](tools/fonts/unhint.py) removed its hints, which bend letters to the pixel grid on Windows. The GPUI source in `vendor/gpui` has its own licenses.
