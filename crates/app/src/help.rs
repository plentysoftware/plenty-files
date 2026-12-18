//! Help and Send feedback (Plenty Core 0.33.0): the app's own Help page (its questions and answers, then More help on
//! the web, the app's page on plentysoftware.org, and Send feedback) and the feedback form (Email it or Report on
//! GitHub, from the person's own email app or GitHub account; nothing is sent by the app itself). Before 0.33.0 Help
//! opened the GitHub README in another app and Send feedback went straight to an email app.

use std::rc::Rc;

use slint::{ComponentHandle, ModelRc, VecModel};

use crate::{FilesWindow, HelpG, HelpItem};

/// The app's own questions for Help, before Plenty Core's shared ones: marking up a PDF (marks.rs).
fn own_questions() -> Vec<(String, String)> {
    ["mark", "sign", "form", "more", "save"]
        .iter()
        .map(|k| {
            (
                files_logic::w(&format!("fh_{k}_q")),
                files_logic::w(&format!("fh_{k}_a")),
            )
        })
        .collect()
}

/// Opens Help.
pub(crate) fn open_help(win: &FilesWindow) {
    let g = win.global::<HelpG>();
    let items: Vec<HelpItem> = plenty_ui::help::items(&own_questions())
        .into_iter()
        .map(|(q, a)| HelpItem {
            question: q.into(),
            answer: a.into(),
        })
        .collect();
    g.set_items(ModelRc::new(VecModel::from(items)));
    g.set_feedback(false);
    g.set_help(true);
}

/// Opens Send feedback, with what its tick box adds (the app's version and the phone's Android).
pub(crate) fn open_feedback(win: &FilesWindow, app: &plenty_ui::settings::App, android: &str) {
    let g = win.global::<HelpG>();
    let sdk = android
        .chars()
        .filter(char::is_ascii_digit)
        .collect::<String>()
        .parse()
        .unwrap_or(0);
    g.set_details(
        plenty_ui::feedback::details(&app.name, Some(&app.version), None, android, sdk, "", "")
            .into(),
    );
    g.set_help(false);
    g.set_feedback(true);
}

/// Wires Help's More help on the web and the form's Email it and Report on GitHub.
pub(crate) fn wire(
    win: &FilesWindow,
    app: impl Fn() -> plenty_ui::settings::App + 'static,
    open_link: impl Fn(&str) + 'static,
    say: impl Fn(&FilesWindow, String) + 'static,
) {
    let app = Rc::new(app);
    let open_link = Rc::new(open_link);
    let g = win.global::<HelpG>();
    {
        let app = app.clone();
        let open_link = open_link.clone();
        g.on_web(move || open_link(&plenty_ui::help::web_page(&app())));
    }
    let weak = win.as_weak();
    g.on_send(move |email, message, add_details| {
        let Some(win) = weak.upgrade() else { return };
        let details = win.global::<HelpG>().get_details().to_string();
        let form = plenty_ui::feedback::Form::new(&app(), &details);
        let link = if email {
            form.email(&message, add_details)
        } else {
            form.github(&message, add_details)
        };
        match link {
            Some(l) => open_link(&l),
            None => say(
                &win,
                plenty_ui::words::word("plenty_core_feedback_empty").to_string(),
            ),
        }
    });
}
