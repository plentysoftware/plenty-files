//! Settings › Other ways to sync (0.20.4's): Sync with another device (pairing by QR code, the paired phones,
//! pairings from Files' sister apps, Sync now, Unpair) and Sync through a folder (choose it, how its files are
//! locked, Sync now, Stop), on Plenty Core's runner (`plenty_sync::phone::runner`), as Plenty Recipes and Plenty
//! Clock do. Files' one record is `files_logic::devices`'s (0.20.4's settings record: the same id, so a phone still on
//! 0.20.4 keeps syncing); the phone's side (the Keystore, the Wi-Fi, the folder) is the shell's, through
//! [`AppPhone`].

use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use files_logic::phone::Phone as _;
use files_logic::{fill, w};
use plenty_sync::family::PairOffer;
use plenty_sync::phone::keep::Lock;
use plenty_sync::phone::runner::{self, PairProblem, Ran};
use plenty_ui::settings::{self, ids, Page, Row, Section};

use crate::third::later;
use crate::{choose, confirm, now_ms, say, show_settings, AppPhone, FilesWindow, Ui};

/// What the pages remember while they're open (the screen's thread only).
#[derive(Default)]
struct Here {
    /// Stops the code being shown.
    pair_stop: Option<Arc<AtomicBool>>,
    /// The person's answer to "Check the code".
    pair_answer: Option<std::sync::mpsc::Sender<bool>>,
    /// Pairings in Files' sister apps, and when they were looked up.
    offers: Vec<(PairOffer, String)>,
    offers_at: i64,
    looking: bool,
    /// The pair being unpaired, or the offer being used.
    unpairing: Option<String>,
    /// A sync started from a page is running.
    running: bool,
}

thread_local! {
    static HERE: RefCell<Here> = RefCell::new(Here::default());
}

fn here<R>(f: impl FnOnce(&mut Here) -> R) -> R {
    HERE.with(|h| f(&mut h.borrow_mut()))
}

/// Problems pairing, in words.
fn problem_words(p: &PairProblem) -> String {
    match p {
        PairProblem::NoWifi => w("plenty_sync_no_wifi"),
        PairProblem::NotACode => w("plenty_sync_not_a_code"),
        PairProblem::OtherApp(a) => fill("plenty_sync_other_app", &[a]),
        PairProblem::CantConnect => w("plenty_sync_cant_connect"),
        PairProblem::Itself => w("plenty_sync_itself"),
        PairProblem::NotPaired | PairProblem::Stopped => w("plenty_sync_not_paired"),
    }
}

/// The folder's name as the page shows it (the last part of its address).
fn folder_name(tree: &str) -> String {
    crate::third::folder_name(tree)
}

// ---------------------------------------------------------------- when it runs

/// The next background sync with your other phones and the folder, at the next whole interval on the clock (so
/// paired phones meet), if anything is set up.
pub(crate) fn schedule(phone: &dyn AppPhone, minutes: i64) {
    if let Some(keep) = phone.sync_keep() {
        if let Some(secs) = files_logic::devices::next_in(phone, &keep, minutes) {
            phone.run_later(files_logic::devices::JOB, secs);
        }
    }
}

// ---------------------------------------------------------------- pages

fn status_of(st: &Ui, phone: &dyn AppPhone) -> Option<settings::OtherSync> {
    let keep = phone.sync_keep()?;
    let now = now_ms();
    let s = keep.status();
    let paired = keep
        .pairs(now)
        .into_iter()
        .map(|p| settings::Paired {
            last: s.pair_sync.get(&p.id).copied().unwrap_or(0),
            problem: s.pair_problem.get(&p.id).cloned(),
            name: p.name,
        })
        .collect();
    let folder_problem = s.folder_problem.clone().or_else(|| {
        (!runner::has_password(&keep, phone.has_backup_password()))
            .then(|| w("plenty_sync_no_backup_password"))
    });
    Some(settings::OtherSync {
        app: w("app_name"),
        phone: true,
        folder: true,
        paired,
        running: here(|h| h.running) || runner::running(&keep),
        folder_name: s
            .folder
            .as_deref()
            .map(|t| s.folder_name.clone().unwrap_or_else(|| folder_name(t))),
        lock: keep.lock().name().into(),
        folder_last: s.folder_sync,
        folder_problem,
        every: st.t().state.own.sync_minutes,
        now,
    })
}

/// Other ways to sync's pages, or None.
pub(crate) fn page(st: &Ui, phone: &dyn AppPhone, id: &str) -> Option<Page> {
    if ![ids::OTHER_SYNC, settings::PHONE, settings::FOLDER, "pair"].contains(&id) {
        return None;
    }
    let o = status_of(st, phone)?;
    match id {
        ids::OTHER_SYNC => Some(settings::other_sync(&o)),
        settings::PHONE => {
            let mut p = settings::phone_sync(&o);
            let offers = here(|h| h.offers.clone());
            if !offers.is_empty() {
                let rows = offers
                    .iter()
                    .map(|(o, app)| Row::Action {
                        title: if o.pairing.name.is_empty() {
                            "?".into()
                        } else {
                            o.pairing.name.clone()
                        },
                        info: Some(fill("plenty_sync_offer_info", &[app])),
                        id: "use_offer",
                        value: Some(w("plenty_sync_offer_use")),
                        danger: false,
                        icon: None,
                    })
                    .collect();
                // after the paired phones
                let at = p.sections.len().min(2);
                p.sections.insert(
                    at,
                    Section {
                        label: Some(w("plenty_sync_offers")),
                        rows,
                    },
                );
            }
            Some(p)
        }
        settings::FOLDER => Some(settings::folder_sync(&o)),
        _ => Some(settings::pair_page(&w("app_name"))),
    }
}

/// Opening the phone page: looks up the sister apps' pairings (away from the screen) when older than a few seconds.
fn look_for_offers(phone: &dyn AppPhone) {
    let Some(keep) = phone.sync_keep() else {
        return;
    };
    if here(|h| h.looking || now_ms() - h.offers_at < 5_000) {
        return;
    }
    here(|h| h.looking = true);
    let mine: Vec<String> = keep
        .pairs(now_ms())
        .into_iter()
        .chain(keep.unpaired(now_ms()))
        .map(|p| p.id)
        .collect();
    phone.pair_offers(
        mine,
        Box::new(move |found| {
            later(move |win, st, phone| {
                let named: Vec<(PairOffer, String)> = found
                    .into_iter()
                    .map(|o| {
                        let app = phone.app_label(&o.from).unwrap_or_else(|| o.from.clone());
                        (o, app)
                    })
                    .collect();
                let changed = here(|h| {
                    let before: Vec<String> =
                        h.offers.iter().map(|(o, _)| o.pairing.id.clone()).collect();
                    let after: Vec<String> =
                        named.iter().map(|(o, _)| o.pairing.id.clone()).collect();
                    h.offers = named;
                    h.offers_at = now_ms();
                    h.looking = false;
                    before != after
                });
                if changed {
                    show_settings(win, st, phone);
                }
            });
        }),
    );
}

fn open(win: &FilesWindow, st: &mut Ui, phone: &dyn AppPhone, page: &str) {
    st.nav.open(page);
    if page == settings::PHONE {
        look_for_offers(phone);
    }
    show_settings(win, st, phone);
}

// ---------------------------------------------------------------- actions

/// An action on Other ways to sync's pages. True when it was one of these.
pub(crate) fn action(win: &FilesWindow, st: &mut Ui, phone: &dyn AppPhone, id: &str) -> bool {
    match id {
        "open_phone" => open(win, st, phone, settings::PHONE),
        "open_folder" => open(win, st, phone, settings::FOLDER),
        "pair" => open(win, st, phone, "pair"),
        "phone_sync_now" | "folder_sync_now" => sync_now(win, st, phone),
        "pair_show" => pair_show(phone),
        "pair_scan" => {
            phone.scan_code(
                &w("plenty_sync_scan_prompt"),
                Box::new(move |code| {
                    let Some(code) = code else { return };
                    later(move |win, _st, phone| pair_scan(win, phone, code));
                }),
            );
        }
        "choose_folder" => {
            phone.pick_folder(Box::new(move |tree| {
                let Some(tree) = tree else { return };
                later(move |win, st, phone| {
                    if let Some(keep) = phone.sync_keep() {
                        keep.set_folder(Some(&tree), Some(&folder_name(&tree)));
                        show_settings(win, st, phone);
                        sync_now(win, st, phone);
                    }
                });
            }));
        }
        "folder_lock" => {
            let Some(keep) = phone.sync_keep() else {
                return true;
            };
            choose(
                win,
                st,
                "folder_lock",
                &w("plenty_sync_lock"),
                vec![
                    ("backup".into(), w("plenty_sync_lock_backup")),
                    ("own".into(), w("plenty_sync_lock_own")),
                    ("none".into(), w("plenty_sync_lock_none")),
                ],
                keep.lock().name(),
            );
        }
        "folder_stop" => confirm(
            win,
            st,
            "folder_stop",
            &w("plenty_sync_folder_stop"),
            &w("plenty_sync_folder_stop_body"),
            &w("plenty_sync_stop"),
            &w("cancel"),
            true,
        ),
        _ => return false,
    }
    true
}

/// A tapped row on the phone page that's one of several of a kind (a paired phone, an offer): its row in its
/// section. True when it was one of these.
pub(crate) fn row_action(
    win: &FilesWindow,
    st: &mut Ui,
    phone: &dyn AppPhone,
    id: &str,
    row: usize,
) -> bool {
    let Some(keep) = phone.sync_keep() else {
        return false;
    };
    match id {
        "unpair" => {
            let Some(p) = keep.pairs(now_ms()).into_iter().nth(row) else {
                return true;
            };
            here(|h| h.unpairing = Some(p.id.clone()));
            let name = p.name.clone();
            phone.pair_used_by(
                p.id.clone(),
                Box::new(move |others| {
                    later(move |win, st, _phone| {
                        let title = fill("plenty_sync_unpair_title", &[&name]);
                        let body = fill("plenty_sync_unpair_body", &[&name]);
                        if others.is_empty() {
                            confirm(
                                win,
                                st,
                                "unpair_here",
                                &title,
                                &body,
                                &w("plenty_sync_unpair"),
                                &w("cancel"),
                                true,
                            );
                        } else {
                            choose(
                                win,
                                st,
                                "unpair_how",
                                &title,
                                vec![
                                    (
                                        "everywhere".into(),
                                        format!(
                                            "{} ({})",
                                            w("plenty_sync_unpair_everywhere"),
                                            fill(
                                                "plenty_sync_unpair_everywhere_info",
                                                &[&others.len().to_string()]
                                            )
                                        ),
                                    ),
                                    (
                                        "here".into(),
                                        fill("plenty_sync_unpair_here", &[&w("app_name")]),
                                    ),
                                ],
                                "here",
                            );
                        }
                    });
                }),
            );
            true
        }
        "use_offer" => {
            let Some((o, app)) = here(|h| h.offers.get(row).cloned()) else {
                return true;
            };
            here(|h| h.unpairing = Some(o.pairing.id.clone()));
            confirm(
                win,
                st,
                "use_offer",
                &fill("plenty_sync_offer_title", &[&o.pairing.name]),
                &fill(
                    "plenty_sync_offer_body",
                    &[&app, &w("app_name"), &o.pairing.name],
                ),
                &w("plenty_sync_offer_use"),
                &w("cancel"),
                false,
            );
            true
        }
        _ => false,
    }
}

/// A confirm dialog's main button. True when it was one of these.
pub(crate) fn confirmed(win: &FilesWindow, st: &mut Ui, phone: &dyn AppPhone, what: &str) -> bool {
    if ![
        "pair_yes",
        "unpair_here",
        "use_offer",
        "folder_stop",
        "lock_none",
    ]
    .contains(&what)
    {
        return false;
    }
    let Some(keep) = phone.sync_keep() else {
        return true;
    };
    match what {
        "pair_yes" => {
            if let Some(tx) = here(|h| h.pair_answer.take()) {
                let _ = tx.send(true);
            }
            say(win, Some(w("plenty_sync_waiting")));
        }
        "unpair_here" => {
            if let Some(id) = here(|h| h.unpairing.take()) {
                keep.remove_pair(&id, true, now_ms());
                // the other phone is told at the next contact
                phone.run_job(files_logic::phone::jobs::SYNC, false);
            }
            show_settings(win, st, phone);
        }
        "use_offer" => {
            let id = here(|h| h.unpairing.take());
            let offer = here(|h| {
                let o = h
                    .offers
                    .iter()
                    .find(|(o, _)| Some(&o.pairing.id) == id.as_ref())
                    .cloned();
                h.offers.retain(|(o, _)| Some(&o.pairing.id) != id.as_ref());
                o
            });
            if let Some((o, _)) = offer {
                match runner::use_pairing(&keep, &o.pairing, now_ms()) {
                    Err(e) => say(win, Some(e)),
                    Ok(()) => sync_now(win, st, phone),
                }
            }
            show_settings(win, st, phone);
        }
        "folder_stop" => {
            phone.stop_folder();
            show_settings(win, st, phone);
        }
        _ => {
            keep.set_lock(Lock::None);
            show_settings(win, st, phone);
        }
    }
    true
}

/// A confirm dialog's other button (or Back). True when it was one of these.
pub(crate) fn cancelled(was: Option<&str>) -> bool {
    match was {
        Some("pair_yes") => {
            if let Some(tx) = here(|h| h.pair_answer.take()) {
                let _ = tx.send(false);
            }
            true
        }
        Some("unpair_here" | "use_offer") => {
            here(|h| h.unpairing = None);
            true
        }
        _ => false,
    }
}

/// A choice made for these pages. True when it was one of these.
pub(crate) fn chose(
    win: &FilesWindow,
    st: &mut Ui,
    phone: &dyn AppPhone,
    what: &str,
    v: &str,
) -> bool {
    if what != "folder_lock" && what != "unpair_how" {
        return false;
    }
    let Some(keep) = phone.sync_keep() else {
        return true;
    };
    if what == "folder_lock" {
        match v {
            "backup" => {
                if phone.has_backup_password() {
                    keep.set_lock(Lock::Backup);
                    show_settings(win, st, phone);
                } else {
                    confirm(
                        win,
                        st,
                        "nothing",
                        &w("plenty_sync_lock"),
                        &w("plenty_sync_no_backup_password"),
                        &w("ok"),
                        &w("cancel"),
                        false,
                    );
                }
            }
            "own" => {
                crate::more::ask_password(
                    win,
                    st,
                    "folder_pw",
                    &w("plenty_sync_password_title"),
                    &w("plenty_sync_password_body"),
                );
            }
            "none" => confirm(
                win,
                st,
                "lock_none",
                &w("plenty_sync_lock_none_title"),
                &w("plenty_sync_lock_none_body"),
                &w("plenty_sync_lock_none_yes"),
                &w("cancel"),
                true,
            ),
            _ => {}
        }
        return true;
    }
    if let Some(id) = here(|h| h.unpairing.take()) {
        keep.remove_pair(&id, true, now_ms());
        if v == "everywhere" {
            phone.unpair_everywhere(id);
        }
        phone.run_job(files_logic::phone::jobs::SYNC, false);
    }
    show_settings(win, st, phone);
    true
}

/// The folder's own password, as typed.
pub(crate) fn folder_password(win: &FilesWindow, st: &Ui, phone: &dyn AppPhone, pass: &str) {
    if let Some(keep) = phone.sync_keep() {
        keep.set_lock(Lock::Own);
        if let Err(e) = keep.set_folder_password(Some(pass)) {
            say(win, Some(e));
        }
    }
    show_settings(win, st, phone);
}

fn sync_now(win: &FilesWindow, st: &mut Ui, phone: &dyn AppPhone) {
    if here(|h| h.running) {
        return;
    }
    here(|h| h.running = true);
    say(win, Some(w("plenty_sync_syncing")));
    show_settings(win, st, phone);
    phone.other_sync(
        runner::NOW_MS,
        true,
        Box::new(move |ran: Ran| {
            later(move |win, st, phone| {
                here(|h| h.running = false);
                say(
                    win,
                    Some(ran.problem.unwrap_or_else(|| w("plenty_sync_done"))),
                );
                schedule(phone, st.t().state.own.sync_minutes);
                crate::refresh(win, st, phone);
            });
        }),
    );
}

// ---------------------------------------------------------------- pairing

fn checker() -> Box<dyn Fn(String, String) -> bool + Send + Sync> {
    Box::new(move |name, code| {
        let (tx, rx) = std::sync::mpsc::channel::<bool>();
        later(move |win, st, _phone| {
            here(|h| h.pair_answer = Some(tx));
            // the code has been used: it goes, and both people check the six digits
            win.set_dialog(0);
            let (title, body, yes, no) = settings::pair_check(&name, &code);
            confirm(win, st, "pair_yes", &title, &body, &yes, &no, false);
        });
        rx.recv_timeout(std::time::Duration::from_secs(180))
            .unwrap_or(false)
    })
}

fn paired(win: &FilesWindow, st: &mut Ui, phone: &dyn AppPhone, r: Result<String, PairProblem>) {
    here(|h| {
        h.pair_stop = None;
        h.pair_answer = None;
    });
    match r {
        Ok(name) => {
            let name = if name.is_empty() {
                w("plenty_sync_phone")
            } else {
                name
            };
            // back to the phone page
            if st.nav.stack.last().map(String::as_str) == Some("pair") {
                st.nav.stack.pop();
            }
            show_settings(win, st, phone);
            // both phones are here and on the same Wi-Fi now: the first sync straight away
            sync_now(win, st, phone);
            say(win, Some(fill("plenty_sync_paired_with", &[&name])));
        }
        Err(PairProblem::Stopped) => {}
        Err(p) => {
            if win.get_dialog() == 13 {
                win.set_dialog(0);
            }
            say(win, Some(problem_words(&p)));
        }
    }
}

fn pair_show(phone: &dyn AppPhone) {
    let stop = Arc::new(AtomicBool::new(false));
    if let Some(old) = here(|h| h.pair_stop.replace(stop.clone())) {
        old.store(true, Ordering::Relaxed);
    }
    phone.pair(
        None,
        Box::new(move |link| {
            later(move |win, _st, _phone| {
                crate::third::show_code(
                    win,
                    &w("plenty_sync_pair_title"),
                    &link,
                    &fill("plenty_sync_qr_hint", &[&w("app_name")]),
                );
            });
        }),
        checker(),
        stop,
        Box::new(move |r| later(move |win, st, phone| paired(win, st, phone, r))),
    );
}

fn pair_scan(win: &FilesWindow, phone: &dyn AppPhone, code: String) {
    say(win, Some(w("plenty_sync_connecting")));
    phone.pair(
        Some(code),
        Box::new(|_| {}),
        checker(),
        Arc::new(AtomicBool::new(false)),
        Box::new(move |r| later(move |win, st, phone| paired(win, st, phone, r))),
    );
}

/// The code was closed before anyone paired: nobody can use it any more. True when a code was showing.
pub(crate) fn code_closed() -> bool {
    match here(|h| h.pair_stop.take()) {
        Some(stop) => {
            stop.store(true, Ordering::Relaxed);
            true
        }
        None => false,
    }
}
