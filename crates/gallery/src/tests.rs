//! What people do in the gallery, with the mouse, with the keyboard, and what they see.

use crate::picture::Stage;
use crate::{Act, Options};
use std::cell::RefCell;
use std::rc::Rc;
use uiui::glass::Appearance;
use uiui::{Presentation, PresentationResult};

/// Somewhere on every page with nothing to press.
const NOWHERE: [f32; 2] = [640.0, 740.0];

struct Person {
    stage: Stage,
    heard: Rc<RefCell<Vec<PresentationResult>>>,
    _listens: gpui::Subscription,
}

impl Person {
    fn at(page: &str) -> Self {
        Self::with(Options { page: page.into(), ..Options::default() })
    }

    fn with(options: Options) -> Self {
        let stage = Stage::new(&Options { picture: Some(String::new()), ..options }).unwrap();
        let heard = Rc::new(RefCell::new(Vec::new()));
        let listens = stage.cx.update(|cx| {
            let host = stage.window.read(cx).unwrap().host.clone();
            let heard = heard.clone();
            cx.subscribe(&host, move |_, result: &PresentationResult, _| heard.borrow_mut().push(result.clone()))
        });
        let mut person = Self { stage, heard, _listens: listens };
        person.wait(3);
        person
    }

    fn wait(&mut self, frames: usize) {
        (0..frames).for_each(|_| self.stage.frame());
    }

    fn drag(&mut self, from: [f32; 2], to: [f32; 2], frames: u8) {
        self.stage.act(Act::Down, from, false);
        self.wait(1);
        for frame in 1..=frames {
            let part = f32::from(frame) / f32::from(frames);
            let at = std::array::from_fn(|axis| from[axis] + (to[axis] - from[axis]) * part);
            self.stage.act(Act::Move, at, true);
            self.wait(1);
        }
        self.stage.act(Act::Up, to, true);
    }

    fn click(&mut self, at: [f32; 2]) {
        self.drag(at, at, 1);
    }

    /// Clicks and waits until nothing moves any more.
    fn choose(&mut self, at: [f32; 2]) {
        self.click(at);
        self.settle();
    }

    fn key(&mut self, key: &str) {
        self.stage.view.simulate_keystrokes(key);
        self.settle();
    }

    fn settle(&mut self) {
        self.wait(120);
    }

    fn open(&self) -> &'static str {
        self.stage.cx.read(|cx| match self.stage.window.read(cx).unwrap().host.read(cx).current() {
            Some(Presentation::Menu(_)) => "menu",
            Some(Presentation::Popover(_)) => "popover",
            Some(Presentation::Dialog(_)) => "dialog",
            Some(Presentation::Sheet(_)) => "sheet",
            Some(Presentation::Tray(_)) => "tray",
            None => "nothing",
        })
    }

    /// The ids that were chosen since the last time, and "-" for what closed without a choice.
    fn heard(&self) -> Vec<String> {
        let name = |result| match result {
            PresentationResult::Action(id) => id.to_string(),
            PresentationResult::Cancelled => "-".into(),
        };
        self.heard.take().into_iter().map(name).collect()
    }

    /// The luminance of the pixels in a rectangle, row by row.
    fn see(&mut self, [left, top, right, bottom]: [usize; 4]) -> Vec<u8> {
        let image = self.stage.picture().unwrap();
        let width = image.size().width.0 as usize;
        let pixel = |x: usize, y: usize| {
            let [b, g, r, _] = image.pixels()[y * width + x].map(u32::from);
            ((2 * r + 5 * g + b) / 8) as u8
        };
        (top..bottom).flat_map(|y| (left..right).map(move |x| (x, y))).map(|(x, y)| pixel(x, y)).collect()
    }
}

const MENU: [f32; 2] = [982.0, 54.0];
const COPY: [f32; 2] = [850.0, 105.0];

#[test]
fn a_menu_tells_what_was_clicked() {
    let mut person = Person::at("Navigation");
    person.choose(MENU);
    assert_eq!(person.open(), "menu");
    person.choose(COPY);
    assert_eq!((person.open(), person.heard()), ("nothing", vec!["Copy".into()]));
}

#[test]
fn one_press_opens_a_menu_and_chooses_from_it() {
    let mut person = Person::at("Navigation");
    person.stage.act(Act::Down, MENU, false);
    person.wait(20);
    assert_eq!(person.open(), "menu");
    person.stage.act(Act::Move, COPY, true);
    person.wait(20);
    person.stage.act(Act::Up, COPY, true);
    person.settle();
    assert_eq!((person.open(), person.heard()), ("nothing", vec!["Copy".into()]));
}

#[test]
fn a_menu_closes_without_a_choice() {
    let mut person = Person::at("Navigation");
    for by_key in [false, true] {
        person.choose(MENU);
        assert_eq!(person.open(), "menu");
        if by_key {
            person.key("escape")
        } else {
            person.choose(NOWHERE)
        }
        assert_eq!((person.open(), person.heard()), ("nothing", vec!["-".into()]));
    }
}

#[test]
fn arrows_and_enter_choose_from_a_menu() {
    let mut person = Person::at("Navigation");
    person.choose(MENU);
    person.key("down");
    person.key("enter");
    assert_eq!((person.open(), person.heard()), ("nothing", vec!["Copy".into()]));
}

#[test]
fn a_submenu_is_seen_at_once_even_while_the_menu_still_opens() {
    let mut person = Person::at("Navigation");
    person.click(MENU);
    person.wait(28);
    person.click([870.0, 250.0]);
    let submenu = [770, 230, 1000, 420];
    let mut seen = vec![person.see(submenu)];
    for _ in 0..60 {
        person.wait(1);
        seen.push(person.see(submenu));
    }
    let apart =
        |a: &[u8], b: &[u8]| a.iter().zip(b).map(|(a, b)| f64::from(a.abs_diff(*b))).sum::<f64>() / a.len() as f64;
    let whole = apart(&seen[0], &seen[60]);
    assert!(apart(&seen[12], &seen[60]) < 0.5 * whole, "the submenu is late");
    for (frame, pair) in seen.windows(2).enumerate().skip(12) {
        let step = apart(&pair[0], &pair[1]);
        assert!(step < 0.2 * whole, "it jumps in frame {frame}: {step} of {whole}");
    }
}

const PLUS: [f32; 2] = [672.0, 292.0];
const PIECE: [f32; 2] = [639.0, 292.0];

#[test]
fn a_morph_splits_into_buttons_and_takes_them_back() {
    let mut person = Person::at("Morph");
    let (chosen, piece) = ([560, 340, 790, 370], [625, 275, 655, 310]);
    let (text, folded) = (person.see(chosen), person.see(piece));
    person.choose(PIECE);
    assert!(person.see(chosen) == text, "a piece that is not out was pressed");
    person.choose(PLUS);
    assert!(person.see(piece) != folded);
    // The first button has moved aside, to the left end.
    person.choose(PIECE);
    assert!(person.see(chosen) != text);
    person.choose([573.0, 292.0]);
    assert!(person.see(piece) == folded);
}

#[test]
fn a_select_shows_what_was_chosen_and_nothing_disabled() {
    let mut person = Person::at("Select");
    let button = [620, 150, 700, 180];
    let apple = person.see(button);
    person.choose([672.0, 163.0]);
    assert_eq!(person.open(), "menu");
    person.choose([655.0, 299.0]);
    assert_eq!((person.open(), person.heard()), ("menu", vec![]), "blueberries are not for sale");
    person.choose([655.0, 255.0]);
    assert_eq!((person.open(), person.heard()), ("nothing", vec!["banana".into()]));
    assert!(person.see(button) != apple);
}

#[test]
fn a_popover_beside_a_button_leaves_it_alone_and_moves_when_told() {
    let mut person = Person::at("Popover");
    let symbol = [660, 340, 684, 364];
    let contrast = |seen: Vec<u8>| seen.iter().max().unwrap() - seen.iter().min().unwrap();
    let (at, below, above) = ([672.0, 352.0], [560, 420, 640, 540], [560, 180, 640, 290]);
    let (rest, empty, picture) = (contrast(person.see(symbol)), person.see(below), person.see(above));
    person.choose(at);
    assert_eq!(person.open(), "popover");
    assert!(contrast(person.see(symbol)) > rest / 2, "the button has changed");
    assert!(person.see(below) != empty && person.see(above) == picture);
    // Side, then Top in its menu.
    person.choose([760.0, 432.0]);
    assert_eq!(person.open(), "menu");
    person.key("down");
    person.key("down");
    person.key("enter");
    assert_eq!((person.open(), person.heard()), ("popover", vec!["Top".into()]));
    assert!(person.see(below) == empty && person.see(above) != picture, "it did not go above the button");
    person.choose(NOWHERE);
    assert_eq!((person.open(), person.heard()), ("nothing", vec!["-".into()]));
}

const DIALOG: [f32; 2] = [420.0, 206.0];

#[test]
fn a_dialog_tells_its_choice_as_it_goes() {
    let mut person = Person::at("Dialog");
    person.choose(DIALOG);
    assert_eq!(person.open(), "dialog");
    person.choose([10.0, 400.0]);
    assert_eq!((person.open(), person.heard()), ("dialog", vec![]), "a click beside a dialog does nothing");
    person.key("left");
    person.stage.view.simulate_keystrokes("enter");
    person.wait(2);
    assert_eq!((person.open(), person.heard()), ("nothing", vec!["OK".into()]));
    person.settle();
    assert_eq!(person.heard(), [""; 0], "it says so once");
    person.choose(DIALOG);
    person.key("escape");
    assert_eq!(person.heard(), ["Cancel"]);
}

const FORMAT: [f32; 2] = [370.0, 54.0];

#[test]
fn a_popover_lets_clicks_through_to_what_is_on_it() {
    let mut person = Person::at("Popover");
    person.choose(FORMAT);
    let switch = [570, 140, 605, 165];
    let before = person.see(switch);
    person.choose([590.0, 152.0]);
    assert_eq!(person.open(), "popover");
    assert_ne!(person.see(switch), before, "the switch did not move");
    person.choose(NOWHERE);
    assert_eq!((person.open(), person.heard()), ("nothing", vec!["-".into()]));
}

#[test]
fn a_popover_opens_again_while_it_closes() {
    let mut person = Person::at("Popover");
    person.choose(FORMAT);
    person.click(NOWHERE);
    person.wait(6);
    assert_eq!(person.open(), "nothing");
    person.choose(FORMAT);
    assert_eq!(person.open(), "popover");
}

#[test]
fn a_button_is_clean_while_its_popover_goes_back_into_it() {
    let mut person = Person::at("Popover");
    // How much darker than white the button and what is around it are.
    let ink = |person: &mut Person| {
        person.see([325, 20, 415, 80]).into_iter().map(|light| u32::from(255 - light)).sum::<u32>()
    };
    let rest = ink(&mut person);
    person.choose(FORMAT);
    person.click(NOWHERE);
    for frame in 0..60 {
        person.wait(1);
        // The glass comes in from below and is a button again at the end.
        // Text between two pixels has a little more ink than at rest.
        if frame >= 10 {
            assert!(ink(&mut person) * 14 < rest * 15, "something is drawn beside the title in frame {frame}");
        }
    }
}

#[test]
fn a_pressed_button_dims_its_title() {
    for (appearance, part) in [(Appearance::Light, 0.2), (Appearance::Dark, 0.4)] {
        let mut person = Person::with(Options { page: "Popover".into(), appearance, ..Options::default() });
        let contrast = |person: &mut Person| {
            let seen = person.see([345, 44, 395, 64]);
            f64::from(seen.iter().max().unwrap() - seen.iter().min().unwrap())
        };
        let rest = contrast(&mut person);
        person.stage.act(Act::Down, FORMAT, false);
        person.wait(1);
        let pressed = contrast(&mut person) / rest;
        assert!((pressed - part).abs() < 0.12, "{pressed} instead of {part}");
        person.stage.act(Act::Up, [500.0, 400.0], true);
        person.settle();
        assert!((contrast(&mut person) - rest).abs() < 3.0);
    }
}

const LARGE: [f32; 2] = [345.0, 154.0];
const STAYS: [f32; 2] = [370.0, 435.0];

#[test]
fn a_sheet_goes_when_it_is_dragged_down_or_left() {
    let mut person = Person::at("Sheet");
    person.choose(LARGE);
    assert_eq!(person.open(), "sheet");
    person.drag([420.0, 70.0], [420.0, 120.0], 10);
    person.settle();
    assert_eq!((person.open(), person.heard()), ("sheet", vec![]), "a short drag springs back");
    person.drag([420.0, 70.0], [420.0, 640.0], 10);
    person.settle();
    assert_eq!((person.open(), person.heard()), ("nothing", vec!["-".into()]));
    person.choose(LARGE);
    person.choose([10.0, 400.0]);
    assert_eq!((person.open(), person.heard()), ("nothing", vec!["-".into()]));
}

#[test]
fn a_sheet_that_stays_only_goes_by_its_button() {
    let mut person = Person::at("Sheet");
    person.choose(STAYS);
    assert_eq!(person.open(), "sheet");
    person.choose([10.0, 400.0]);
    person.key("escape");
    person.drag([420.0, 70.0], [420.0, 640.0], 10);
    person.settle();
    assert_eq!((person.open(), person.heard()), ("sheet", vec![]));
}

#[test]
fn a_dark_sheet_can_be_told_from_a_dark_page() {
    let mut person = Person::with(Options { page: "Sheet".into(), appearance: Appearance::Dark, ..Options::default() });
    person.choose(LARGE);
    let (sheet, page) = (person.see([700, 60, 710, 70]), person.see([900, 600, 910, 610]));
    assert!(sheet[0] > page[0] + 20, "{} on {}", sheet[0], page[0]);
}

#[test]
fn a_tab_is_chosen_by_a_click_and_by_dragging_the_lens() {
    let mut person = Person::at("Tab Bar");
    let page = [600, 200, 700, 300];
    let mut tabs = vec![person.see(page)];
    let bar = |x: f32| [x, 720.0];
    for x in [672.0, 758.0] {
        person.choose(bar(x));
        tabs.push(person.see(page));
    }
    person.drag(bar(758.0), bar(586.0), 20);
    person.settle();
    let last = person.see(page);
    assert!(tabs[0] != tabs[1] && tabs[1] != tabs[2] && tabs[2] != tabs[0]);
    assert!(last == tabs[0], "the lens did not reach the first tab");
}

#[test]
fn a_tab_bar_folds_into_a_circle_and_opens_again() {
    let mut person = Person::at("Tab Bar");
    let end = [540, 690, 600, 748];
    let whole = person.see(end);
    person.choose([672.0, 640.0]);
    assert!(person.see(end) != whole);
    person.choose([672.0, 717.0]);
    assert!(person.see(end) == whole);
}

#[test]
fn dark_mode_is_one_click_away() {
    let mut person = Person::at("Controls");
    let page = [500, 700, 510, 710];
    assert!(person.see(page)[0] > 200);
    person.choose([264.0, 730.0]);
    assert!(person.see(page)[0] < 40);
}

#[test]
fn the_light_of_a_stretched_button_ends_where_its_glass_does() {
    let mut person = Person::with(Options {
        page: "Buttons".into(),
        appearance: Appearance::Dark,
        bare: true,
        size: [2400.0, 768.0],
        ..Options::default()
    });
    person.stage.act(Act::Down, [1273.0, 164.0], false);
    person.wait(2);
    person.stage.act(Act::Move, [2390.0, 164.0], true);
    person.wait(45);
    let (corner, middle) = (person.see([1306, 148, 1312, 149]), person.see([1330, 148, 1331, 149])[0]);
    assert!(corner.iter().all(|light| light.abs_diff(middle) < 10), "{corner:?} beside {middle}");
}

const SIDE: [f32; 2] = [760.0, 436.0];
const ALIGN: [f32; 2] = [760.0, 478.0];
const PLACEMENT: [f32; 2] = [672.0, 352.0];

#[test]
fn a_popover_can_be_used_while_a_menu_above_it_still_closes() {
    let mut person = Person::at("Popover");
    person.choose(PLACEMENT);
    person.choose(ALIGN);
    assert_eq!(person.open(), "menu");
    person.click(NOWHERE);
    person.wait(2);
    assert_eq!(person.open(), "popover");
    person.click(SIDE);
    assert_eq!(person.open(), "menu");
    person.key("escape");
    // The keyboard is back in the popover as well, and its second escape closes that.
    person.stage.view.simulate_keystrokes("escape");
    person.wait(2);
    assert_eq!(person.open(), "nothing");
}

#[test]
fn a_menu_goes_back_to_where_its_button_has_moved() {
    let mut person = Person::at("Popover");
    person.choose(PLACEMENT);
    person.choose(ALIGN);
    // Start, which moves the popover to the right.
    person.stage.view.simulate_keystrokes("up");
    person.stage.view.simulate_keystrokes("enter");
    person.wait(50);
    let near = [520, 380, 1000, 560];
    let landed = person.see(near);
    person.settle();
    let rest = person.see(near);
    let off = landed.iter().zip(&rest).filter(|(a, b)| a.abs_diff(**b) > 24).count();
    assert!(off < 100, "{off} pixels are elsewhere");
}

#[test]
fn the_ring_stays_while_the_mouse_moves_and_goes_with_a_click() {
    let mut person = Person::at("Buttons");
    let whole = [330, 0, 1024, 768];
    person.stage.act(Act::Move, [900.0, 700.0], false);
    person.settle();
    let rest = person.see(whole);
    // Past all pages in the sidebar, to the buttons.
    for _ in 0..19 {
        person.stage.view.simulate_keystrokes("tab");
    }
    person.settle();
    let ring = person.see(whole);
    assert!(ring != rest);
    person.stage.act(Act::Move, [901.0, 700.0], false);
    person.settle();
    assert!(person.see(whole) == ring, "the ring is gone");
    person.choose([901.0, 700.0]);
    assert!(person.see(whole) == rest, "the ring is still there");
}

#[test]
fn tab_scrolls_to_what_it_reaches() {
    let mut person = Person::with(Options { page: "Dialog".into(), size: [1024.0, 400.0], ..Options::default() });
    // Back from the settings to the last row of the page.
    let page = [340, 90, 1000, 400];
    let before = person.see(page);
    person.key("shift-tab");
    let after = person.see(page);
    let changed = before.iter().zip(&after).filter(|(a, b)| a.abs_diff(**b) > 24).count();
    assert!(changed > 3000, "only {changed} pixels have changed");
}

#[test]
fn a_tray_opens_and_escape_sends_it_away() {
    let mut person = Person::at("Tray");
    let open = [672.0, 299.0];
    person.choose(open);
    assert_eq!(person.open(), "tray");
    person.key("escape");
    assert_eq!((person.open(), person.heard()), ("nothing", vec!["-".into()]));
}
