//! UiUi's samples of its alert.

use crate::page;
use gpui::{Context, Entity, SharedString, Window, prelude::*};
use uiui::colors::DynamicColor;
use uiui::{Dialog, DialogAction, PresentationHost, PresentationResult};

struct Sample {
    section: &'static str,
    name: &'static str,
    title: &'static str,
    message: &'static str,
    actions: fn() -> Vec<DialogAction>,
}

fn action(label: &'static str) -> DialogAction {
    DialogAction::new(label, label)
}

const SAMPLES: [Sample; 9] = [
    Sample {
        section: "Actions",
        name: "One Action",
        title: "Saved",
        message: "Your changes have been saved.",
        actions: || vec![action("OK")],
    },
    Sample {
        section: "Actions",
        name: "Two Actions",
        title: "Title",
        message: "A message that explains what happens.",
        actions: || vec![action("Cancel").cancels(), action("OK")],
    },
    Sample {
        section: "Actions",
        name: "Three Actions",
        title: "Title",
        message: "A message that explains what happens.",
        actions: || vec![action("Delete").destructive(), action("Cancel").cancels(), action("OK")],
    },
    Sample {
        section: "Actions",
        name: "Long Action Titles",
        title: "Choose a Format",
        message: "Actions whose titles do not fit side by side are stacked.",
        actions: || vec![action("Keep Original Format"), action("Convert to Most Compatible")],
    },
    Sample {
        section: "Action Styles",
        name: "Preferred Action",
        title: "Save Changes?",
        message: "Your edits will be lost if you don't save them.",
        actions: || vec![action("Cancel").cancels(), action("Save").preferred()],
    },
    Sample {
        section: "Action Styles",
        name: "Destructive Action",
        title: "Delete Photo?",
        message: "This photo will be deleted from all your devices.",
        actions: || vec![action("Cancel").cancels(), action("Delete").destructive()],
    },
    Sample {
        section: "Action Styles",
        name: "Disabled Action",
        title: "Sign In Required",
        message: "Continue is unavailable until you sign in.",
        actions: || vec![action("Cancel").cancels(), action("Continue").disabled()],
    },
    Sample {
        section: "Text",
        name: "Title Only",
        title: "Turn Off Notifications?",
        message: "",
        actions: || vec![action("Cancel").cancels(), action("Turn Off")],
    },
    Sample {
        section: "Text",
        name: "Message Only",
        title: "",
        message: "A message without a title is set in the body style.",
        actions: || vec![action("OK")],
    },
];

pub struct Dialogs {
    host: Entity<PresentationHost>,
    asked: bool,
    pub chosen: Option<SharedString>,
}

impl Dialogs {
    pub fn new(host: Entity<PresentationHost>, cx: &mut Context<Self>) -> Self {
        cx.subscribe(&host, |page, _, result: &PresentationResult, cx| {
            if std::mem::take(&mut page.asked)
                && let PresentationResult::Action(id) = result
            {
                page.chosen = Some(id.clone());
                cx.notify();
            }
        })
        .detach();
        Self { host, asked: false, chosen: None }
    }
}

impl Render for Dialogs {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let sections = ["Actions", "Action Styles", "Text"].map(|heading| {
            let rows: Vec<_> = SAMPLES
                .iter()
                .filter(|sample| sample.section == heading)
                .map(|sample| {
                    page::row(sample.name, sample.name, cx).on_click(cx.listener(move |page, _, window, cx| {
                        page.asked = true;
                        let dialog = Dialog {
                            title: sample.title.into(),
                            message: sample.message.into(),
                            actions: (sample.actions)(),
                            ..Dialog::default()
                        };
                        page.host.update(cx, |host, cx| host.present_dialog(dialog, window, cx));
                    }))
                })
                .collect();
            let note = (heading == "Actions").then_some("Up to two actions share a row when their titles fit.");
            page::section(heading, rows, note, cx)
        });
        let chosen = self.chosen.as_ref().map_or("None".into(), |id| SharedString::from(format!("Chose “{id}”.")));
        let result = gpui::div()
            .id("result")
            .h(gpui::px(52.0))
            .px(gpui::px(page::MARGIN))
            .flex()
            .items_center()
            .text_color(page::color(DynamicColor::SECONDARY_LABEL, cx))
            .child(chosen);
        page::scrolls("dialogs").children(sections).child(page::section("Last Action", [result], None, cx))
    }
}
