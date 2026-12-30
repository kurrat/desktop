//! Nimbra's widgets on the Windows desktop: small windows of the app's own that show what the
//! Mac's widgets do (`widget_kinds`, `app::widget_content`). Unread has the count of unread
//! mail, Accounts the count of each account, and Inbox the newest conversations of every
//! inbox. A click opens what it is on, and a conversation there has buttons to mark it done
//! and to reply, as on a Mac. Each is turned on by itself (Settings › General).
//!
//! Windows has no widgets on the desktop for an app to offer: its own are in a panel, and
//! only for an app installed as a package. So Nimbra draws these itself, in windows that
//! take no keyboard and have no taskbar button, and stay behind every other one, or over
//! them all for a widget set so (`Show`). They are there while Nimbra runs (in the tray
//! too), and gone when it quits. Nothing is written for them but which are on, how, and
//! where they were put (`desktop_widget.json`): no mail leaves the app.
//!
//! They follow the app as the Mac's widgets do (`Nimbra::follow_widgets`): nothing is worked
//! out for one that is off.

use std::cell::RefCell;
use std::collections::HashMap;
use std::time::{Duration, Instant};

use gpui::{
    App, AppContext as _, Bounds, Context, Entity, FontWeight, IntoElement, MouseButton, Render,
    Role, WeakEntity, Window, WindowHandle, div, point, prelude::*, px, size,
};

use crate::a11y::Accessible as _;
use crate::app::Nimbra;
use crate::theme::Theme;
use crate::widget_kinds::{Account, Content, Conversation, Kind, Press, Pressed};

/// The Inbox widget's size. A widget is never resized (`popup::open`): with fewer
/// conversations, or accounts, the rest of its window is see-through.
// Wider by its two buttons and their gaps (2 × 26 + 2 × 9).
const WIDTH: f32 = 410.;
const HEADER: f32 = 40.;
const ROW: f32 = 48.;
/// The line that says how many wait in Gatekeeper, while any do.
const GATE: f32 = 34.;
/// What a click on that line opens (`Nimbra::open_desktop_widget_link`).
pub const GATEKEEPER_LINK: &str = "nimbra://gatekeeper";
/// What a click on the accounts that have no line of their own opens: Nimbra as it is.
const EVERY_LINK: &str = "nimbra://inbox";
/// The most conversations it has room for: `widget_content::CONVERSATIONS`.
const ROWS: f32 = 6.;
/// The line that offers Undo after Done, while it does.
const UNDO: f32 = 34.;
/// The Unread widget's size, and how many accounts it has a dot for, as on a Mac.
const UNREAD_WIDTH: f32 = 150.;
const UNREAD_HEIGHT: f32 = 118.;
const DOTS: usize = 8;
/// The Accounts widget's width, an account's line, and how many it has room for: past that
/// the last line counts the rest.
const ACCOUNTS_WIDTH: f32 = 220.;
const ACCOUNT: f32 = 30.;
const ACCOUNTS: usize = 6;
/// Around the card in its window, so its edge is never cut at a scale such as 125%.
const MARGIN: f32 = 6.;
/// From the screen's corner, where the Inbox one opens the first time, and between that one
/// and the others beside it.
const FROM_CORNER: f32 = 24.;
const BETWEEN: f32 = 12.;
/// How often a widget looks at the theme, at where it is, and whether the desktop was brought
/// in front of every window.
const LOOK: Duration = Duration::from_millis(500);
/// How long Undo is offered after Done, until the app says (`widget_content::SAID_FOR`).
const UNDO_FOR: Duration = Duration::from_secs(6);
/// How often it follows the pointer while it is dragged.
const DRAG: Duration = Duration::from_millis(16);
/// How far the pointer moves (screen pixels) before a press on the heading is a drag.
const SLACK: i32 = 4;

/// A widget's card, without the margin around it.
fn card_size(kind: Kind) -> (f32, f32) {
    match kind {
        Kind::Unread => (UNREAD_WIDTH, UNREAD_HEIGHT),
        Kind::Accounts => (ACCOUNTS_WIDTH, HEADER + ACCOUNTS as f32 * ACCOUNT + 8. + 2.),
        Kind::Inbox => (WIDTH, HEADER + GATE + UNDO + ROWS * ROW + 2.),
    }
}

/// Where a widget opens the first time: how far left of the main screen's top right corner
/// its right edge is, and how far down its top. Inbox in the corner, Unread beside it and
/// Accounts under that one.
fn first_place(kind: Kind) -> (f32, f32) {
    let beside = FROM_CORNER + WIDTH + 2. * MARGIN + BETWEEN;
    match kind {
        Kind::Inbox => (FROM_CORNER, FROM_CORNER),
        Kind::Unread => (beside, FROM_CORNER),
        Kind::Accounts => (beside, FROM_CORNER + UNREAD_HEIGHT + 2. * MARGIN + BETWEEN),
    }
}

/// Whether a widget is on, and where it was put.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
struct Placed {
    on: bool,
    /// Over every other window, not behind them. Counts while it is `on`.
    top: bool,
    /// Its window's top left corner, in screen pixels.
    at: Option<(i32, i32)>,
}

/// The widgets' preferences: this computer's own, in `desktop_widget.json` in the data
/// folder.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
struct Prefs {
    /// The Inbox one's are written with no name, as they were while it was the only one.
    #[serde(flatten)]
    inbox: Placed,
    unread: Placed,
    accounts: Placed,
}

/// How a widget is shown (Settings › General).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Show {
    Off,
    /// On the desktop, behind every other window.
    Behind,
    /// Over every other window.
    OnTop,
}

impl Placed {
    fn show(&self) -> Show {
        match (self.on, self.top) {
            (false, _) => Show::Off,
            (true, false) => Show::Behind,
            (true, true) => Show::OnTop,
        }
    }
}

impl Prefs {
    fn of(&self, kind: Kind) -> Placed {
        match kind {
            Kind::Unread => self.unread,
            Kind::Accounts => self.accounts,
            Kind::Inbox => self.inbox,
        }
    }

    fn of_mut(&mut self, kind: Kind) -> &mut Placed {
        match kind {
            Kind::Unread => &mut self.unread,
            Kind::Accounts => &mut self.accounts,
            Kind::Inbox => &mut self.inbox,
        }
    }
}

#[derive(Default)]
struct State {
    prefs: Prefs,
    app: Option<WeakEntity<Nimbra>>,
    open: HashMap<Kind, (WindowHandle<Widget>, Entity<Widget>)>,
}

thread_local! {
    static STATE: RefCell<State> = RefCell::new(State::default());
}

fn prefs_path() -> Option<std::path::PathBuf> {
    crate::folders::data_file("desktop_widget.json")
}

fn parse(bytes: &[u8]) -> Prefs {
    serde_json::from_slice(bytes).unwrap_or_default()
}

/// The saved preferences. A test copy (`window_frame::kept`) reads none and has the widgets
/// only when `NIMBRA_WIDGETS` asks for them.
fn load() -> Prefs {
    if !crate::window_frame::kept() {
        let all = Placed {
            on: std::env::var_os("NIMBRA_WIDGETS").is_some(),
            top: false,
            at: None,
        };
        return Prefs {
            inbox: all,
            unread: all,
            accounts: all,
        };
    }
    prefs_path()
        .and_then(|path| std::fs::read(path).ok())
        .map(|bytes| parse(&bytes))
        .unwrap_or_default()
}

/// Saves them off the main thread, written whole or not at all.
fn save(prefs: Prefs) {
    let Some(path) = prefs_path().filter(|_| crate::window_frame::kept()) else {
        return;
    };
    std::thread::spawn(move || {
        let written = serde_json::to_vec(&prefs)
            .map_err(std::io::Error::other)
            .and_then(|json| crate::folders::write_whole(&path, &json));
        if written.is_err() {
            eprintln!("nimbra: could not save the desktop widgets' preferences");
        }
    });
}

fn set_prefs(change: impl FnOnce(&mut Prefs)) {
    let prefs = STATE.with_borrow_mut(|state| {
        let before = state.prefs;
        change(&mut state.prefs);
        (state.prefs != before).then_some(state.prefs)
    });
    if let Some(prefs) = prefs {
        save(prefs);
    }
}

/// As the app starts: the widgets that were left on open.
pub fn install(app: WeakEntity<Nimbra>, cx: &mut App) {
    let prefs = load();
    STATE.with_borrow_mut(|state| {
        state.prefs = prefs;
        state.app = Some(app);
    });
    for kind in Kind::ALL {
        if prefs.of(kind).on {
            cx.defer(move |cx| open(kind, cx));
        }
    }
}

/// How a widget is shown (Settings › General).
pub fn shown(kind: Kind) -> Show {
    STATE.with_borrow(|state| state.prefs.of(kind).show())
}

/// Sets how a widget is shown: it comes, goes, or changes its place among the windows at
/// once.
pub fn set_shown(kind: Kind, show: Show, cx: &mut App) {
    set_prefs(|prefs| {
        let placed = prefs.of_mut(kind);
        placed.on = show != Show::Off;
        // Off keeps which of the two it was, for nothing: on again says it anew.
        placed.top = show == Show::OnTop;
    });
    cx.defer(move |cx| {
        if show == Show::Off {
            return close(kind, cx);
        }
        open(kind, cx);
        // One that was open already moves to its new place.
        let open = STATE.with_borrow(|state| state.open.get(&kind).map(|(window, _)| *window));
        if let Some(window) = open {
            window
                .update(cx, |_, window, _| {
                    platform::set_top(window, show == Show::OnTop)
                })
                .ok();
        }
    });
}

/// What a widget shows now (`Nimbra::draw_widget_again`).
pub fn show(kind: Kind, content: Content, cx: &mut App) {
    let Some((_, widget)) = STATE.with_borrow(|state| state.open.get(&kind).cloned()) else {
        return;
    };
    widget.update(cx, |widget, cx| {
        if widget.content.as_ref() != Some(&content) {
            // The app says what was pressed and for how long Undo takes it back: it knows
            // of a press here too, so this is no longer the widget's own guess.
            widget.undo_until = content
                .pressed
                .as_ref()
                .map(|pressed| Instant::now() + Duration::from_millis(pressed.after));
            widget.taken = None;
            widget.content = Some(content);
            cx.notify();
        }
    });
}

/// Closes the widgets when they are the only windows left: the app quits with its last
/// window (`main`), and these are none to keep it open for.
pub fn close_if_alone(cx: &mut App) {
    let open: Vec<WindowHandle<Widget>> = STATE.with_borrow(|state| {
        let open = state.open.values();
        open.map(|(window, _)| *window).collect()
    });
    let windows = cx.windows();
    let ours = |window: &gpui::AnyWindowHandle| open.iter().any(|open| *window == (*open).into());
    if open.is_empty() || !windows.iter().all(ours) {
        return;
    }
    STATE.with_borrow_mut(|state| state.open.clear());
    for window in open {
        window
            .update(cx, |_, window, _| window.remove_window())
            .ok();
    }
}

fn open(kind: Kind, cx: &mut App) {
    let (app, open, placed) = STATE.with_borrow(|state| {
        (
            state.app.clone().and_then(|app| app.upgrade()),
            state.open.get(&kind).cloned(),
            state.prefs.of(kind),
        )
    });
    let (at, top) = (placed.at, placed.top);
    let Some(app) = app else {
        return;
    };
    if open.is_some_and(|(window, _)| cx.windows().contains(&window.into())) {
        return;
    }
    let (width, height) = card_size(kind);
    let bounds = Bounds::new(
        point(px(0.), px(0.)),
        size(px(width + 2. * MARGIN), px(height + 2. * MARGIN)),
    );
    let weak = app.downgrade();
    let mut view = None;
    let opened = cx.open_window_sync(
        gpui::WindowOptions {
            window_bounds: Some(gpui::WindowBounds::Windowed(bounds)),
            titlebar: None,
            // No taskbar button, and no keyboard: a click in it leaves the window in use so.
            kind: gpui::WindowKind::PopUp,
            focus: false,
            is_movable: false,
            is_resizable: false,
            is_minimizable: false,
            window_background: gpui::WindowBackgroundAppearance::Transparent,
            ..Default::default()
        },
        |window, cx| {
            platform::put_on_desktop(window, at, top, first_place(kind), width + 2. * MARGIN);
            let widget = cx.new(|cx| {
                Widget::look(window, cx);
                Widget {
                    kind,
                    app: weak,
                    content: None,
                    dark: crate::theme::shown_dark(),
                    dragged: false,
                    undo_until: None,
                    taken: None,
                    heard: false,
                }
            });
            view = Some(widget.clone());
            widget
        },
    );
    let (Ok(window), Some(view)) = (opened, view) else {
        eprintln!("nimbra: a desktop widget could not be opened");
        return;
    };
    STATE.with_borrow_mut(|state| state.open.insert(kind, (window, view)));
    app.update(cx, |app, cx| app.desktop_widget_opened(kind, cx));
}

fn close(kind: Kind, cx: &mut App) {
    let (app, open) = STATE.with_borrow_mut(|state| (state.app.clone(), state.open.remove(&kind)));
    if let Some((window, _)) = open {
        window
            .update(cx, |_, window, _| window.remove_window())
            .ok();
    }
    if let Some(app) = app.and_then(|app| app.upgrade()) {
        app.update(cx, |app, _| app.desktop_widget_closed(kind));
    }
}

pub struct Widget {
    kind: Kind,
    app: WeakEntity<Nimbra>,
    /// What it shows. Nothing until the app has worked it out the first time.
    content: Option<Content>,
    dark: bool,
    /// It is being dragged by its heading.
    dragged: bool,
    /// Until when Undo is offered for the last Done.
    undo_until: Option<Instant>,
    /// The conversation Done took off the list here, and its place, until the app says what
    /// the list is: Undo puts it back at once.
    taken: Option<(usize, Conversation)>,
    /// A screen reader is on for this window: only then are the words for it put together.
    heard: bool,
}

impl Widget {
    /// Looks every `LOOK` for as long as the window is open. It goes with the app.
    fn look(window: &mut Window, cx: &mut Context<Self>) {
        cx.spawn_in(window, async move |this, cx| {
            loop {
                cx.background_executor().timer(LOOK).await;
                let keep = this.update_in(cx, |widget, window, cx| {
                    if widget.app.upgrade().is_none() {
                        window.remove_window();
                        return false;
                    }
                    let dark = crate::theme::shown_dark();
                    if widget.dark != dark {
                        widget.dark = dark;
                        cx.notify();
                    }
                    // Undo is offered for a while only.
                    if widget
                        .undo_until
                        .is_some_and(|until| until <= Instant::now())
                    {
                        widget.forget_press();
                        cx.notify();
                    }
                    if !widget.dragged {
                        platform::keep_on_desktop(window);
                        if let Some(at) = platform::place(window) {
                            let kind = widget.kind;
                            set_prefs(|prefs| prefs.of_mut(kind).at = Some(at));
                        }
                    }
                    true
                });
                if !matches!(keep, Ok(true)) {
                    break;
                }
            }
        })
        .detach();
    }

    /// A press on the heading: the window follows the pointer until the button is let go.
    /// Let go where it was pressed, it was a click, and Nimbra comes in front.
    ///
    /// Moved here and not by Windows (a title bar's drag): a window that takes no keyboard
    /// is not drawn while Windows moves it.
    fn drag(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (Some(from), Some(start)) = (platform::pointer(), platform::place(window)) else {
            return;
        };
        if std::mem::replace(&mut self.dragged, true) {
            return;
        }
        cx.spawn_in(window, async move |this, cx| {
            let mut moved = false;
            loop {
                cx.background_executor().timer(DRAG).await;
                let held = platform::button_held();
                let followed = this.update_in(cx, |_, window, _| {
                    let Some(now) = platform::pointer() else {
                        return;
                    };
                    let by = (now.0 - from.0, now.1 - from.1);
                    moved |= by.0.abs() > SLACK || by.1.abs() > SLACK;
                    if moved {
                        platform::move_to(window, (start.0 + by.0, start.1 + by.1));
                    }
                });
                if !held || followed.is_err() {
                    break;
                }
            }
            this.update_in(cx, |widget, _, cx| {
                widget.dragged = false;
                if !moved {
                    crate::show_main_window(cx);
                }
            })
            .ok();
        })
        .detach();
    }

    /// Undo is no longer offered.
    fn forget_press(&mut self) {
        self.undo_until = None;
        self.taken = None;
        if let Some(content) = &mut self.content {
            content.pressed = None;
        }
    }

    /// Done on the conversation `link` opens: it leaves the list at once, with Undo offered
    /// in its place, and the app is told (`Nimbra::desktop_widget_pressed`), which says what
    /// the list is a moment later.
    fn done(&mut self, link: &str, cx: &mut Context<Self>) {
        let Some(content) = &mut self.content else {
            return;
        };
        let rows = &mut content.list.conversations;
        let Some(at) = rows.iter().position(|row| row.link == link) else {
            return;
        };
        let row = rows.remove(at);
        content.pressed = Some(Pressed {
            said: content.done.clone(),
            sender: row.sender.clone(),
            link: row.link.clone(),
            after: UNDO_FOR.as_millis() as u64,
        });
        self.taken = Some((at, row));
        self.undo_until = Some(Instant::now() + UNDO_FOR);
        self.tell(Press::Done, link, cx);
        cx.notify();
    }

    /// Undo of the last Done: the conversation is back where it was.
    fn undo(&mut self, cx: &mut Context<Self>) {
        let pressed = self.content.as_mut().and_then(|c| c.pressed.take());
        let Some(pressed) = pressed else {
            return;
        };
        if let (Some((at, row)), Some(content)) = (self.taken.take(), &mut self.content) {
            let rows = &mut content.list.conversations;
            rows.insert(at.min(rows.len()), row);
        }
        self.undo_until = None;
        self.tell(Press::Undo, &pressed.link, cx);
        cx.notify();
    }

    fn tell(&self, press: Press, link: &str, cx: &mut App) {
        if let Some(app) = self.app.upgrade() {
            app.update(cx, |app, cx| app.desktop_widget_pressed(press, link, cx));
        }
    }

    /// Nimbra in front, on what `link` names (`Nimbra::open_inbox_link`).
    fn follow(&self, link: &str, cx: &mut App) {
        crate::show_main_window(cx);
        if let Some(app) = self.app.upgrade() {
            app.update(cx, |app, cx| app.open_desktop_widget_link(link, cx));
        }
    }

    fn row(
        &self,
        t: &Theme,
        index: usize,
        shown: &Conversation,
        words: &Words,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let link = shown.link.clone();
        let account = shown.account.as_ref();
        let color = account
            .and_then(|account| account.color.as_deref())
            .and_then(crate::theme::hex_color);
        let named = account.map(|account| account.short.clone());
        let hover = t.hover;
        // For a screen reader, only while one listens: as the list's rows say it, then the
        // account with several.
        let said = self.heard.then(|| {
            let unread = if shown.unread {
                words.unread.as_str()
            } else {
                ""
            };
            let account = named.as_deref().unwrap_or_default();
            let row = t!(
                "list-row-a11y",
                sender = shown.sender.as_str(),
                subject = shown.subject.as_str(),
                time = shown.time.as_str()
            );
            crate::a11y::spoken_join([unread, &*row, account])
        });
        div()
            .id(("desktop-widget-conversation", index))
            .role(Role::ListItem)
            .when_some(said, |row, said| row.aria_label(said))
            .aria_position_in_set(index + 1)
            .aria_size_of_set(words.rows)
            .h(px(ROW))
            .px(px(12.))
            .flex()
            .items_center()
            .gap(px(9.))
            .cursor_pointer()
            .hover(move |row| row.bg(hover))
            .on_click(cx.listener(move |widget, _, _, cx| widget.follow(&link, cx)))
            // The account's colour, with several accounts.
            .child(
                div()
                    .flex_none()
                    .w(px(3.))
                    .h(px(28.))
                    .rounded(px(2.))
                    .when_some(color, |bar, color| bar.bg(color)),
            )
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.))
                    .flex()
                    .flex_col()
                    .gap(px(1.))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            // Unread: a dot in the accent's colour and the sender in bold, as
                            // in the list. Read mail is plain and fainter.
                            .when(shown.unread, |line| {
                                line.child(
                                    div().flex_none().size(px(7.)).rounded_full().bg(t.violet),
                                )
                            })
                            .child(
                                div()
                                    .flex_1()
                                    .min_w(px(0.))
                                    .truncate()
                                    .text_size(px(13.))
                                    .text_color(if shown.unread { t.text } else { t.text2 })
                                    .when(shown.unread, |sender| {
                                        sender.font_weight(FontWeight::BOLD)
                                    })
                                    .child(shown.sender.clone()),
                            )
                            // Which account, with several.
                            .children(named.filter(|name| !name.is_empty()).map(|name| {
                                div()
                                    .flex_none()
                                    .max_w(px(90.))
                                    .truncate()
                                    .text_size(px(11.))
                                    .text_color(t.text3)
                                    .child(name)
                            }))
                            .child(
                                div()
                                    .flex_none()
                                    .text_size(px(11.))
                                    .text_color(t.faint)
                                    .child(shown.time.clone()),
                            ),
                    )
                    .child(
                        div()
                            .truncate()
                            .text_size(px(12.))
                            .text_color(if shown.unread { t.text } else { t.text3 })
                            .child(shown.subject.clone()),
                    ),
            )
            // Reply and Done, where they do something. A press on one is not a click on
            // the row.
            .when(shown.acts, |row| {
                let (reply, done) = (shown.reply.clone(), shown.link.clone());
                row.child(
                    self.button(t, ("desktop-widget-reply", index), "reply")
                        .a11y_button(words.reply.clone())
                        .on_click(cx.listener(move |widget, _, _, cx| {
                            cx.stop_propagation();
                            widget.follow(&reply, cx);
                        })),
                )
                .child(
                    self.button(t, ("desktop-widget-done", index), "done")
                        .a11y_button(words.done.clone())
                        .on_click(cx.listener(move |widget, _, _, cx| {
                            cx.stop_propagation();
                            widget.done(&done, cx);
                        })),
                )
            })
            .into_any_element()
    }

    /// A small button of a conversation.
    fn button(
        &self,
        t: &Theme,
        id: (&'static str, usize),
        icon: &str,
    ) -> gpui::Stateful<gpui::Div> {
        let hover = t.hover;
        div()
            .id(id)
            .flex_none()
            .size(px(26.))
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(6.))
            .cursor_pointer()
            .hover(move |button| button.bg(hover))
            .child(crate::ui::icon(icon, 15., t.text2))
    }
}

/// What a screen reader is told of the Inbox widget's rows and their buttons, in the app's
/// language (`Content`'s own words).
struct Words {
    unread: String,
    reply: String,
    done: String,
    /// How many conversations are listed.
    rows: usize,
}

/// A widget's card: the rest of its window is see-through.
fn card(t: &Theme) -> gpui::Div {
    div()
        .w_full()
        .flex()
        .flex_col()
        .overflow_hidden()
        .rounded(px(12.))
        .bg(t.surface)
        .border_1()
        .border_color(t.border_strong)
}

/// An account's colour, or none where it has none.
fn dot(color: Option<&str>) -> gpui::Div {
    div()
        .flex_none()
        .size(px(8.))
        .rounded_full()
        .when_some(color.and_then(crate::theme::hex_color), |dot, color| {
            dot.bg(color)
        })
}

impl Widget {
    /// The count of unread mail, and a dot for each account that has some. Dragged anywhere;
    /// a click has Nimbra in front.
    fn unread(&mut self, t: &Theme, cx: &mut Context<Self>) -> gpui::AnyElement {
        let content = self.content.clone().unwrap_or_default();
        // "12 unread", as the Inbox widget's caption has it. A screen reader's press has Nimbra
        // in front, as a click does (`drag`).
        let said = (self.heard)
            .then(|| t!("widgets-unread-count", count = content.count.as_str()).to_string());
        card(t)
            .id("desktop-widget-unread")
            .role(Role::Button)
            .when_some(said, |card, said| card.aria_label(said))
            .on_a11y_action(gpui::AccessibleAction::Click, |_, _, cx| {
                crate::show_main_window(cx)
            })
            .h(px(UNREAD_HEIGHT))
            .px(px(16.))
            .justify_center()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|widget, _, window, cx| widget.drag(window, cx)),
            )
            .child(
                div()
                    .truncate()
                    .text_size(px(40.))
                    .line_height(px(46.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(t.text)
                    .child(content.count),
            )
            .child(
                div()
                    .truncate()
                    .text_size(px(13.))
                    .text_color(t.text2)
                    .child(content.caption),
            )
            .child(
                div().h(px(8.)).mt(px(8.)).flex().gap(px(5.)).children(
                    content
                        .accounts
                        .iter()
                        .take(DOTS)
                        .map(|account| dot(account.color.as_deref())),
                ),
            )
            .into_any_element()
    }

    /// Each account with its count. A click opens its inbox.
    fn accounts(&mut self, t: &Theme, cx: &mut Context<Self>) -> gpui::AnyElement {
        let content = self.content.clone().unwrap_or_default();
        let title = match content.title.is_empty() {
            true => t!("widgets-accounts").to_string(),
            false => content.title,
        };
        let mut shown = content.accounts;
        // What has no room is counted in the last line, as on a Mac.
        if shown.len() > ACCOUNTS {
            let left = shown.len() - (ACCOUNTS - 1);
            shown.truncate(ACCOUNTS - 1);
            shown.push(Account {
                name: format!("+{left}"),
                short: String::new(),
                letter: String::new(),
                count: String::new(),
                unread: false,
                color: None,
                link: EVERY_LINK.to_string(),
            });
        }
        let hover = t.hover;
        let heard = self.heard;
        let rows = shown.into_iter().enumerate().map(|(index, account)| {
            let link = account.link;
            let rest = account.count.is_empty();
            // "Gmail, 3 unread"; the last line that counts the rest says only that.
            let said = heard.then(|| {
                let count = match rest {
                    true => String::new(),
                    false => t!("widgets-unread-count", count = account.count.as_str()).to_string(),
                };
                crate::a11y::spoken_join([account.name.as_str(), count.as_str()])
            });
            div()
                .id(("desktop-widget-account", index))
                .role(Role::Button)
                .when_some(said, |row, said| row.aria_label(said))
                .h(px(ACCOUNT))
                .px(px(14.))
                .flex()
                .items_center()
                .gap(px(8.))
                .cursor_pointer()
                .hover(move |row| row.bg(hover))
                .on_click(cx.listener(move |widget, _, _, cx| widget.follow(&link, cx)))
                .text_size(px(13.))
                .when(!rest, |row| row.child(dot(account.color.as_deref())))
                .child(
                    div()
                        .flex_1()
                        .min_w(px(0.))
                        .truncate()
                        .text_color(if rest { t.text2 } else { t.text })
                        .child(match account.short.is_empty() {
                            true => account.name,
                            false => account.short,
                        }),
                )
                .child(
                    div()
                        .flex_none()
                        .text_color(if account.unread { t.text } else { t.faint })
                        .when(account.unread, |count| count.font_weight(FontWeight::BOLD))
                        .child(account.count),
                )
        });
        let rows: Vec<_> = rows.collect();
        card(t)
            .id("desktop-widget-accounts")
            .role(Role::Group)
            .aria_label(title.clone())
            .pb(px(8.))
            .child(
                div()
                    .id("desktop-widget-heading")
                    .role(Role::Heading)
                    .aria_label(title.clone())
                    .h(px(HEADER))
                    .px(px(14.))
                    .flex()
                    .items_center()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|widget, _, window, cx| widget.drag(window, cx)),
                    )
                    .text_size(px(13.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(t.text)
                    .child(title),
            )
            .children(rows)
            .into_any_element()
    }

    /// The newest conversations of every inbox, and how many wait in Gatekeeper.
    fn inbox(&mut self, t: &Theme, cx: &mut Context<Self>) -> gpui::AnyElement {
        let content = self.content.clone();
        let title = content
            .as_ref()
            .map(|content| content.title.clone())
            .unwrap_or_else(|| t!("widgets-inbox").to_string());
        let caption = content
            .as_ref()
            .map(|content| content.caption.clone())
            .unwrap_or_default();
        let words = content.as_ref().map(|content| Words {
            unread: content.unread.clone(),
            reply: content.reply.clone(),
            done: content.done.clone(),
            rows: content.list.conversations.len(),
        });
        let rows: Vec<gpui::AnyElement> = content
            .iter()
            .zip(&words)
            .flat_map(|(content, words)| {
                let rows = content.list.conversations.iter().enumerate();
                rows.map(move |row| (row, words))
            })
            .map(|((index, shown), words)| self.row(t, index, shown, words, cx))
            .collect();
        // The heading says the count beside it too: "Inbox, 12 unread".
        let heading = (self.heard).then(|| crate::a11y::spoken_join([&title, &caption]));
        let waiting = content
            .as_ref()
            .map(|content| content.waiting.clone())
            .filter(|waiting| !waiting.is_empty());
        // Undo, for as long as the last Done can be taken back.
        let pressed = content
            .as_ref()
            .and_then(|content| Some((content.pressed.clone()?, content.undo.clone())))
            .filter(|_| self.undo_until.is_some_and(|until| until > Instant::now()));
        let empty = content
            .filter(|content| content.list.conversations.is_empty())
            .map(|content| content.empty);
        card(t)
            .id("desktop-widget-inbox")
            .role(Role::Group)
            .aria_label(title.clone())
            .child(
                div()
                    .id("desktop-widget-heading")
                    .role(Role::Heading)
                    .when_some(heading, |d, heading| d.aria_label(heading))
                    .h(px(HEADER))
                    .px(px(14.))
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|widget, _, window, cx| widget.drag(window, cx)),
                    )
                    .child(
                        div()
                            .flex_1()
                            .text_size(px(13.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(t.text)
                            .child(title.clone()),
                    )
                    .child(
                        div()
                            .flex_none()
                            .text_size(px(12.))
                            .text_color(t.violet)
                            .child(caption),
                    ),
            )
            .children(waiting.map(|waiting| {
                let hover = t.hover;
                div()
                    .id("desktop-widget-gatekeeper")
                    .a11y_button(waiting.clone())
                    .h(px(GATE))
                    .px(px(14.))
                    .flex()
                    .items_center()
                    .cursor_pointer()
                    .hover(move |line| line.bg(hover))
                    .text_size(px(12.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(t.violet)
                    .on_click(cx.listener(|widget, _, _, cx| widget.follow(GATEKEEPER_LINK, cx)))
                    .child(waiting)
            }))
            .children(pressed.map(|(pressed, undo)| {
                let hover = t.hover;
                div()
                    .h(px(UNDO))
                    .px(px(14.))
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .text_size(px(12.))
                    .child(
                        // Said when it comes: "Done, Ana Kovač".
                        div()
                            .id("desktop-widget-pressed")
                            .role(Role::Status)
                            .aria_live(gpui::Live::Polite)
                            .when(self.heard, |d| {
                                d.aria_label(crate::a11y::spoken_join([
                                    &pressed.said,
                                    &pressed.sender,
                                ]))
                            })
                            .flex_1()
                            .min_w(px(0.))
                            .truncate()
                            .text_color(t.text2)
                            .child(format!("{} · {}", pressed.said, pressed.sender)),
                    )
                    .child(
                        div()
                            .id("desktop-widget-undo")
                            .a11y_button(undo.clone())
                            .flex_none()
                            .px(px(8.))
                            .py(px(3.))
                            .rounded(px(6.))
                            .cursor_pointer()
                            .hover(move |button| button.bg(hover))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(t.violet)
                            .on_click(cx.listener(|widget, _, _, cx| widget.undo(cx)))
                            .child(undo),
                    )
            }))
            .child(
                div()
                    .id("desktop-widget-conversations")
                    .role(Role::List)
                    .aria_label(title)
                    .children(rows),
            )
            .children(empty.map(|empty| {
                div()
                    .id("desktop-widget-empty")
                    .role(Role::Label)
                    .aria_label(empty.clone())
                    .h(px(ROW))
                    .px(px(14.))
                    .flex()
                    .items_center()
                    .text_size(px(12.))
                    .text_color(t.text3)
                    .child(empty)
            }))
            .into_any_element()
    }
}

impl Render for Widget {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        crate::a11y::note_listening(window);
        self.heard = window.is_a11y_active();
        let t = Theme::of(self.dark);
        let card = match self.kind {
            Kind::Unread => self.unread(&t, cx),
            Kind::Accounts => self.accounts(&t, cx),
            Kind::Inbox => self.inbox(&t, cx),
        };
        div()
            .size_full()
            .p(px(MARGIN))
            .font_family(crate::theme::SANS)
            .line_height(px(17.))
            .child(card)
    }
}

/// The window among the others on the screen.
mod platform {
    use std::cell::{Cell, RefCell};

    use windows::Win32::Foundation::{HWND, POINT, RECT};
    use windows::Win32::Graphics::Gdi::{
        GetMonitorInfoW, MONITOR_DEFAULTTONULL, MONITOR_DEFAULTTOPRIMARY, MONITORINFO,
        MonitorFromPoint, MonitorFromRect,
    };
    use windows::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook};
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON};
    use windows::Win32::UI::WindowsAndMessaging::{
        EVENT_SYSTEM_FOREGROUND, GW_HWNDPREV, GetClassNameW, GetCursorPos, GetForegroundWindow,
        GetWindow, GetWindowRect, HWND_BOTTOM, HWND_NOTOPMOST, HWND_TOPMOST, IsWindow,
        IsWindowVisible, KillTimer, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, SetTimer,
        SetWindowPos, WINEVENT_OUTOFCONTEXT,
    };

    use crate::popup::hwnd;

    /// How often, and how many times, the widget is looked at again after the desktop was
    /// said to be in front (`front_changed`).
    const AGAIN_MS: u32 = 30;
    const AGAINS: u8 = 10;

    thread_local! {
        /// The widgets' windows (`put_on_desktop`), which may have closed since. With each,
        /// whether the desktop is in front of every window (Show desktop), and it over that;
        /// and whether it is one kept over every window (`set_top`), which is left there.
        static WIDGETS: RefCell<Vec<(isize, bool, bool)>> = const { RefCell::new(Vec::new()) };
        /// Windows says when another window comes in front (`watch_front`).
        static WATCHED: Cell<bool> = const { Cell::new(false) };
        /// The timer of `look_again` while it runs, and how many looks it has left.
        static TIMER: Cell<usize> = const { Cell::new(0) };
        static AGAIN: Cell<u8> = const { Cell::new(0) };
    }

    fn rect(window: HWND) -> Option<RECT> {
        let mut at = RECT::default();
        // SAFETY: a plain query on the main thread, with a live window of this process.
        unsafe { GetWindowRect(window, &mut at) }.ok()?;
        Some(at)
    }

    /// The window's top left corner, in screen pixels.
    pub fn place(window: &gpui::Window) -> Option<(i32, i32)> {
        rect(hwnd(window)?).map(|at| (at.left, at.top))
    }

    pub fn move_to(window: &gpui::Window, (x, y): (i32, i32)) {
        let Some(window) = hwnd(window) else {
            return;
        };
        // SAFETY: a plain Win32 call on the main thread, with a live window of this process.
        unsafe {
            let _ = SetWindowPos(
                window,
                None,
                x,
                y,
                0,
                0,
                SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
            );
        }
    }

    /// The pointer, in screen pixels.
    pub fn pointer() -> Option<(i32, i32)> {
        let mut at = POINT::default();
        // SAFETY: a plain query.
        unsafe { GetCursorPos(&mut at) }.ok()?;
        Some((at.x, at.y))
    }

    pub fn button_held() -> bool {
        // SAFETY: a plain query.
        unsafe { GetAsyncKeyState(i32::from(VK_LBUTTON.0)) < 0 }
    }

    /// The widgets' windows that are open.
    fn widgets() -> Vec<HWND> {
        WIDGETS.with_borrow_mut(|widgets| {
            // SAFETY: a plain query.
            widgets.retain(|(window, ..)| unsafe { IsWindow(Some(as_window(*window))) }.as_bool());
            widgets
                .iter()
                .map(|(window, ..)| as_window(*window))
                .collect()
        })
    }

    fn as_window(window: isize) -> HWND {
        HWND(window as *mut _)
    }

    fn raised(window: HWND) -> bool {
        WIDGETS.with_borrow(|widgets| {
            let mut widgets = widgets.iter();
            widgets.any(|(widget, raised, _)| *widget == window.0 as isize && *raised)
        })
    }

    fn set_raised(window: HWND, now: bool) {
        WIDGETS.with_borrow_mut(|widgets| {
            for (widget, raised, _) in widgets.iter_mut() {
                if *widget == window.0 as isize {
                    *raised = now;
                }
            }
        });
    }

    /// Whether `window` is one kept over every window.
    fn on_top(window: HWND) -> bool {
        WIDGETS.with_borrow(|widgets| {
            let mut widgets = widgets.iter();
            widgets.any(|(widget, _, top)| *widget == window.0 as isize && *top)
        })
    }

    /// Over every other window (`top`), or behind them all on the desktop.
    fn order(window: HWND, top: bool) {
        // SAFETY: plain Win32 calls on the main thread, with a live window of this process.
        unsafe {
            let _ = SetWindowPos(
                window,
                Some(if top { HWND_TOPMOST } else { HWND_NOTOPMOST }),
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
            );
            if !top {
                let _ = SetWindowPos(
                    window,
                    Some(HWND_BOTTOM),
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
                );
            }
        }
    }

    /// Moves an open widget over every other window, or back behind them.
    pub fn set_top(window: &gpui::Window, top: bool) {
        let Some(window) = hwnd(window) else {
            return;
        };
        WIDGETS.with_borrow_mut(|widgets| {
            for (widget, raised, kept) in widgets.iter_mut() {
                if *widget == window.0 as isize {
                    *raised = false;
                    *kept = top;
                }
            }
        });
        order(window, top);
    }

    /// Behind every other window (GPUI opens a pop-up over them all) unless it is one kept
    /// on `top`, and where it was left: `at`, while a screen still shows that place. Else `first` from the main screen's top
    /// right corner (`first_place`), in the pixels of a window `wide` across as this one is.
    pub fn put_on_desktop(
        window: &gpui::Window,
        at: Option<(i32, i32)>,
        top: bool,
        first: (f32, f32),
        wide: f32,
    ) {
        let Some(window) = hwnd(window) else {
            return;
        };
        let Some(now) = rect(window) else {
            return;
        };
        let known = window.0 as isize;
        WIDGETS.with_borrow_mut(|widgets| {
            widgets.retain(|(widget, ..)| *widget != known);
            widgets.push((known, false, top));
        });
        watch_front();
        let (width, height) = (now.right - now.left, now.bottom - now.top);
        let scale = width as f32 / wide;
        let first = ((first.0 * scale) as i32, (first.1 * scale) as i32);
        // SAFETY: plain Win32 calls on the main thread, with a live window of this process.
        unsafe {
            let shown = |(x, y): &(i32, i32)| {
                let there = RECT {
                    left: *x,
                    top: *y,
                    right: x + width,
                    bottom: y + height,
                };
                !MonitorFromRect(&there, MONITOR_DEFAULTTONULL).is_invalid()
            };
            let (x, y) = at.filter(shown).unwrap_or_else(|| {
                let screen = MonitorFromPoint(POINT::default(), MONITOR_DEFAULTTOPRIMARY);
                let mut info = MONITORINFO {
                    cbSize: std::mem::size_of::<MONITORINFO>() as u32,
                    ..Default::default()
                };
                if GetMonitorInfoW(screen, &mut info).as_bool() {
                    let free = info.rcWork;
                    (free.right - width - first.0, free.top + first.1)
                } else {
                    (now.left, now.top)
                }
            });
            let _ = SetWindowPos(
                window,
                None,
                x,
                y,
                0,
                0,
                SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
            );
        }
        order(window, top);
    }

    /// Whether `window` is the desktop: the icons' window, or the one Windows puts in front
    /// of every window for Show desktop.
    fn is_desktop(window: HWND) -> bool {
        let mut name = [0u16; 32];
        // SAFETY: a plain query, into a buffer of the length given.
        let length = unsafe { GetClassNameW(window, &mut name) }.max(0) as usize;
        let name = String::from_utf16_lossy(&name[..length.min(name.len())]);
        name == "WorkerW" || name == "Progman"
    }

    /// Show desktop (Win+D, the taskbar's corner) puts the desktop in front of every window,
    /// this one too: it is then shown over the desktop, until another window is in use,
    /// and put behind them all again. Looked at every `LOOK`, and at once when another
    /// window comes in front (`watch_front`).
    pub fn keep_on_desktop(window: &gpui::Window) {
        if let Some(window) = hwnd(window) {
            keep(window);
        }
    }

    fn keep(window: HWND) {
        // One kept over every window is over the desktop too.
        if on_top(window) {
            return;
        }
        let raised = raised(window);
        // SAFETY: plain Win32 calls on the main thread; a window that is gone has none
        // before it, and no class.
        let now = unsafe {
            if raised {
                let front = GetForegroundWindow();
                if front.is_invalid() || widgets().contains(&front) || is_desktop(front) {
                    return;
                }
                let _ = SetWindowPos(
                    window,
                    Some(HWND_NOTOPMOST),
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
                );
                let _ = SetWindowPos(
                    window,
                    Some(HWND_BOTTOM),
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
                );
                false
            } else if covered(window) && is_desktop(GetForegroundWindow()) {
                let _ = SetWindowPos(
                    window,
                    Some(HWND_TOPMOST),
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
                );
                true
            } else {
                false
            }
        };
        set_raised(window, now);
    }

    /// Whether the desktop is in front of `window`.
    fn covered(window: HWND) -> bool {
        // SAFETY: plain queries on the main thread.
        unsafe {
            // The windows in front of this one, nearest first.
            let mut before = GetWindow(window, GW_HWNDPREV);
            while let Ok(other) = before {
                if IsWindowVisible(other).as_bool() && is_desktop(other) {
                    return true;
                }
                before = GetWindow(other, GW_HWNDPREV);
            }
        }
        false
    }

    /// Has Windows say when another window comes in front, so the widget is back over the
    /// desktop at once after Show desktop, not at the next look: until then it was gone for
    /// up to half a second. Once, for as long as the app runs: with no widget open it does
    /// nothing.
    fn watch_front() {
        if WATCHED.with(|watched| watched.replace(true)) {
            return;
        }
        // SAFETY: a hook in this process alone (`WINEVENT_OUTOFCONTEXT`), called on this
        // thread, the main one, from its message loop; never taken off.
        unsafe {
            let _ = SetWinEventHook(
                EVENT_SYSTEM_FOREGROUND,
                EVENT_SYSTEM_FOREGROUND,
                None,
                Some(front_changed),
                0,
                0,
                WINEVENT_OUTOFCONTEXT,
            );
        }
    }

    /// Looks at every widget, and says whether one is still behind the desktop while that
    /// is in front.
    fn keep_all() -> bool {
        let widgets = widgets();
        for window in &widgets {
            keep(*window);
        }
        // SAFETY: a plain query.
        let desktop = is_desktop(unsafe { GetForegroundWindow() });
        desktop
            && widgets
                .iter()
                .any(|window| !raised(*window) && !on_top(*window))
    }

    unsafe extern "system" fn front_changed(
        _hook: HWINEVENTHOOK,
        _event: u32,
        _front: HWND,
        _object: i32,
        _child: i32,
        _thread: u32,
        _time: u32,
    ) {
        // The desktop is said to be in front a moment before it is put there: looked at
        // again shortly, a few times.
        if keep_all() {
            AGAIN.with(|again| again.set(AGAINS));
            if TIMER.with(Cell::get) == 0 {
                // SAFETY: a plain Win32 call on the main thread.
                let timer = unsafe { SetTimer(None, 0, AGAIN_MS, Some(look_again)) };
                TIMER.with(|kept| kept.set(timer));
            }
        }
    }

    unsafe extern "system" fn look_again(_window: HWND, _message: u32, _id: usize, _time: u32) {
        let more = keep_all();
        let left = AGAIN.with(|again| again.replace(again.get().saturating_sub(1)));
        if left <= 1 || !more {
            // SAFETY: this thread's own timer.
            unsafe {
                let _ = KillTimer(None, TIMER.with(|timer| timer.replace(0)));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_widget_is_off_unless_turned_on() {
        assert_eq!(parse(b"not json"), Prefs::default());
        for kind in Kind::ALL {
            assert_eq!(parse(b"{}").of(kind).show(), Show::Off);
        }
    }

    /// The file of the time with the Inbox widget alone is still read, and each widget is
    /// kept by itself.
    #[test]
    fn each_widget_has_its_own_preferences() {
        let put = parse(br#"{"on":true,"at":[-1200,40]}"#);
        assert!(put.inbox.on);
        assert_eq!(put.inbox.at, Some((-1200, 40)));
        assert!(!put.unread.on && !put.accounts.on);

        let mut prefs = put;
        prefs.of_mut(Kind::Accounts).on = true;
        prefs.of_mut(Kind::Accounts).at = Some((10, 20));
        let again = parse(&serde_json::to_vec(&prefs).unwrap());
        assert_eq!(again, prefs);
        assert!(again.of(Kind::Inbox).on && !again.of(Kind::Unread).on);
        assert_eq!(again.of(Kind::Accounts).at, Some((10, 20)));
    }

    fn account(name: &str, count: &str) -> Account {
        Account {
            name: name.into(),
            short: name.into(),
            letter: String::new(),
            count: count.into(),
            unread: !count.is_empty(),
            color: Some("#6e5cf6".into()),
            link: format!("nimbra://inbox/{name}"),
        }
    }

    fn conversation(sender: &str, subject: &str, unread: bool, account: &str) -> Conversation {
        Conversation {
            sender: sender.into(),
            subject: subject.into(),
            time: "9:30".into(),
            unread,
            initials: String::new(),
            tone: [String::new(), String::new()],
            link: format!("nimbra://inbox/{account}?thread={sender}"),
            reply: format!("nimbra://inbox/{account}?thread={sender}&reply"),
            acts: true,
            account: Some(self::account(account, "1")),
        }
    }

    /// A widget alone in a test window, showing `content`, with a screen reader on.
    fn heard(
        app: &mut gpui::TestAppContext,
        kind: Kind,
        content: Content,
    ) -> &mut gpui::VisualTestContext {
        let (_, cx) = app.add_window_view(|_, _| Widget {
            kind,
            app: WeakEntity::new_invalid(),
            content: Some(content),
            dark: true,
            dragged: false,
            undo_until: None,
            taken: None,
            heard: false,
        });
        crate::app::a11y_tests::screen_reader_on(cx);
        cx
    }

    #[test]
    fn a_screen_reader_is_told_the_unread_count_as_a_button() {
        use crate::app::a11y_tests::A11yTree;
        let mut app = gpui::TestAppContext::single();
        let content = Content {
            count: "12".into(),
            caption: t!("widgets-unread").to_string(),
            ..Content::default()
        };
        let cx = heard(&mut app, Kind::Unread, content);
        let tree = A11yTree::of(cx);
        let unread = tree.expect("Button", &t!("widgets-unread-count", count = "12"));
        assert!(
            unread.actions().contains(&"Click"),
            "{:?}",
            unread.actions()
        );
    }

    #[test]
    fn a_screen_reader_is_told_each_account_with_its_unread_mail() {
        use crate::app::a11y_tests::A11yTree;
        let mut app = gpui::TestAppContext::single();
        let content = Content {
            title: t!("widgets-accounts").to_string(),
            accounts: vec![account("Gmail", "3"), account("iCloud", "0")],
            ..Content::default()
        };
        let cx = heard(&mut app, Kind::Accounts, content);
        let tree = A11yTree::of(cx);
        let group = tree.expect("Group", &t!("widgets-accounts"));
        tree.expect("Heading", &t!("widgets-accounts"));
        let said = |name: &str, count: &str| {
            crate::a11y::spoken_join([name, &*t!("widgets-unread-count", count = count)])
        };
        let gmail = tree.expect("Button", &said("Gmail", "3"));
        tree.expect("Button", &said("iCloud", "0"));
        assert!(tree.descendants(&group).iter().any(|n| n.key == gmail.key));
        assert!(gmail.actions().contains(&"Click"), "{:?}", gmail.actions());
    }

    /// The Inbox widget is a list of conversations, each with its buttons; Done says what
    /// was done and offers Undo, which a screen reader can press too.
    #[test]
    fn a_screen_reader_reads_the_inbox_widget_and_presses_done_and_undo() {
        use crate::app::a11y_tests::{A11yTree, press};
        let mut app = gpui::TestAppContext::single();
        let (title, caption) = (
            t!("widgets-inbox").to_string(),
            t!("widgets-unread-count", count = "1").to_string(),
        );
        let mut content = Content {
            title: title.clone(),
            caption: caption.clone(),
            unread: t!("list-row-unread-a11y").to_string(),
            done: "Done".into(),
            reply: "Reply".into(),
            undo: "Undo".into(),
            waiting: t!("widgets-gatekeeper", n = 2).to_string(),
            ..Content::default()
        };
        content.list.conversations = vec![
            conversation("Ana", "Lunch", true, "Gmail"),
            conversation("Jonah", "Roadmap", false, "iCloud"),
        ];
        let cx = heard(&mut app, Kind::Inbox, content);
        let tree = A11yTree::of(cx);
        tree.expect("Group", &title);
        tree.expect("Heading", &crate::a11y::spoken_join([&title, &caption]));
        tree.expect("Button", &t!("widgets-gatekeeper", n = 2));
        let list = tree.expect("List", &title);
        let rows = tree.children(&list);
        assert_eq!(rows.len(), 2, "{}", tree.dump());
        assert!(rows.iter().all(|row| row.role() == "ListItem"));
        let row = |sender: &str, subject: &str| {
            t!(
                "list-row-a11y",
                sender = sender,
                subject = subject,
                time = "9:30"
            )
            .to_string()
        };
        let unread = t!("list-row-unread-a11y").to_string();
        let ana = crate::a11y::spoken_join([&unread, &row("Ana", "Lunch"), "Gmail"]);
        assert_eq!(rows[0].label(), Some(ana.as_str()));
        // Read mail is not called unread.
        let jonah = crate::a11y::spoken_join([&row("Jonah", "Roadmap"), "iCloud"]);
        assert_eq!(rows[1].label(), Some(jonah.as_str()));
        assert_eq!(
            (rows[0].position_in_set(), rows[0].size_of_set()),
            (Some(1), Some(2))
        );
        let buttons: Vec<_> = (tree.children(&rows[0]).iter())
            .filter(|node| node.role() == "Button")
            .map(|node| node.label().unwrap_or_default().to_string())
            .collect();
        assert_eq!(buttons, ["Reply", "Done"]);
        assert!(tree.find("Button", "Undo").is_none());

        let done = (tree.children(&rows[0]).into_iter())
            .find(|node| node.label() == Some("Done"))
            .expect("Done");
        press(cx, &done);
        cx.run_until_parked();
        let tree = A11yTree::of(cx);
        let said = tree.expect("Status", &crate::a11y::spoken_join(["Done", "Ana"]));
        assert!(said.live().is_some(), "{}", tree.dump());
        assert_eq!(tree.children(&tree.expect("List", &title)).len(), 1);

        press(cx, &tree.expect("Button", "Undo"));
        cx.run_until_parked();
        let tree = A11yTree::of(cx);
        assert_eq!(tree.children(&tree.expect("List", &title)).len(), 2);
        assert!(tree.with_role("Status").is_empty(), "{}", tree.dump());
    }

    /// A widget turned on before it could be kept on top is behind the other windows, as it
    /// was; on top is kept by itself for each, and means nothing for one that is off.
    #[test]
    fn a_widget_is_behind_the_windows_unless_kept_on_top() {
        let before =
            parse(br#"{"on":true,"unread":{"on":true,"top":true},"accounts":{"top":true}}"#);
        assert_eq!(before.of(Kind::Inbox).show(), Show::Behind);
        assert_eq!(before.of(Kind::Unread).show(), Show::OnTop);
        assert_eq!(before.of(Kind::Accounts).show(), Show::Off);
        let again = parse(&serde_json::to_vec(&before).unwrap());
        assert_eq!(again, before);
    }
}
