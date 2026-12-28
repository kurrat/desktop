//! The desktop widgets (`macos/Widgets`), the app's side: what they show, and telling macOS
//! when that changes.
//!
//! A widget is a program of its own that macOS starts when it wants it drawn, and that can
//! open nothing of Nimbra's: no store, no Keychain, no network. It asks the running app over
//! a socket only Nimbra's own widgets are answered on (`mcp::peer::signed_as`), draws the
//! answer and ends. Nimbra writes no mail to a file for them.
//!
//! The Inbox widget has buttons too: macOS starts the same program for a press, which tells
//! the app over the same socket. The app only acts on a conversation it had that widget show
//! (`Nimbra::widget_pressed`).
//!
//! Until a widget asks, nothing is worked out for them: with none on the desktop they cost
//! nothing. Once one has, the app compares what it would be told now with what it was told
//! last, and asks macOS to draw it again when they differ (`Nimbra::follow_widgets`), until
//! macOS says it was taken away.

use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::net::UnixStream;
use std::sync::mpsc::{SyncSender, sync_channel};
use std::time::Duration;

use serde::Serialize;

use crate::integration::{self, Event};

/// The widgets' program, as its signature names it.
const IDENTIFIER: &str = "com.riangle.nimbra.widgets";

/// The socket's name in the data folder; `macos/Widgets` and its entitlements name it too.
const SOCKET: &str = "widget.sock";

/// How long a widget is given to say which it is, and the app to work out its answer.
/// macOS gives a widget a few seconds in all.
const PATIENCE: Duration = Duration::from_secs(4);

/// The longest line a widget says: a button, and the link of a conversation.
const LINE: u64 = 4096;

/// Which widget asks: its `kind` in `macos/Widgets`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    Unread,
    Accounts,
    Inbox,
}

impl Kind {
    pub const ALL: [Kind; 3] = [Kind::Unread, Kind::Accounts, Kind::Inbox];

    pub fn name(self) -> &'static str {
        match self {
            Kind::Unread => "unread",
            Kind::Accounts => "accounts",
            Kind::Inbox => "inbox",
        }
    }

    fn named(name: &str) -> Option<Kind> {
        Self::ALL.into_iter().find(|kind| kind.name() == name)
    }
}

/// A button of the Inbox widget, by the word it says in `macos/Widgets`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Press {
    Done,
    /// Takes back the last one, for as long as the widget offers it.
    Undo,
}

impl Press {
    fn named(name: &str) -> Option<Press> {
        match name {
            "done" => Some(Press::Done),
            "undo" => Some(Press::Undo),
            _ => None,
        }
    }
}

/// What a widget says, a line: which it is, to be told what to show, or the button pressed
/// and its conversation's link.
#[derive(Clone, Debug, PartialEq)]
enum Said {
    Show(Kind),
    Pressed(Press, String),
}

impl Said {
    fn read(line: &str) -> Option<Said> {
        match line.split_once(' ') {
            None => Kind::named(line).map(Said::Show),
            Some((press, link)) => Some(Said::Pressed(Press::named(press)?, link.to_string())),
        }
    }
}

/// What a widget draws, in the app's language. Each is told only what it shows.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Content {
    pub title: String,
    /// The Dock badge's number, as it is written there ("0" for none).
    pub count: String,
    /// What the number counts ("Unread"), or the number in words ("12 unread").
    pub caption: String,
    pub accounts: Vec<Account>,
    /// The Inbox widget's conversations.
    pub list: List,
    /// The button pressed last there, for as long as Undo takes it back.
    pub pressed: Option<Pressed>,
    /// What is said in place of no conversations.
    pub empty: String,
    /// What a screen reader says of an unread one.
    pub unread: String,
    /// What its buttons are called.
    pub done: String,
    pub reply: String,
    pub undo: String,
}

impl Content {
    /// What the widget comes to show by itself: Undo going is no reason to have it drawn again.
    pub fn settled(&self) -> Content {
        Content {
            pressed: None,
            ..self.clone()
        }
    }
}

/// The conversations of the Inbox widget, for either of its sizes.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct List {
    /// The newest of every account.
    pub conversations: Vec<Conversation>,
    /// With several accounts, what a large widget shows instead unless told to have them all
    /// together: each under its account.
    pub groups: Vec<Group>,
    /// The accounts with unread mail there was no room for in `groups`.
    pub rest: Vec<Account>,
}

/// What a button did to a conversation, which has left the list.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Pressed {
    pub said: String,
    pub sender: String,
    pub link: String,
    /// In how many milliseconds Undo goes.
    pub after: u64,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Group {
    pub account: Account,
    pub conversations: Vec<Conversation>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Account {
    pub name: String,
    /// A name with room in a small widget, and the letter that tells the account where macOS
    /// draws every colour the same (`widget_content::short_names`).
    pub short: String,
    pub letter: String,
    pub count: String,
    pub unread: bool,
    /// `#rrggbb`.
    pub color: Option<String>,
    pub link: String,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Conversation {
    pub sender: String,
    pub subject: String,
    pub time: String,
    pub unread: bool,
    /// The sender's initials, and the two colours behind them (`#rrggbb`).
    pub initials: String,
    pub tone: [String; 2],
    pub link: String,
    /// Opens it with a reply to write.
    pub reply: String,
    /// Whether its buttons do something.
    pub acts: bool,
    /// The account it is in, with several.
    pub account: Option<Account>,
}

/// Answers the widgets for as long as the app runs, and has the ones on the desktop drawn
/// again now that there is someone to ask. Not in a build with no widgets (`cargo run`),
/// where only other programs could ask. Nor with sample mail, whose answers would show in
/// the widgets of the Nimbra the user runs, unless `NIMBRA_WIDGETS` asks for it.
pub fn start() {
    if bundled("PlugIns/NimbraWidgets.appex").is_none()
        || (crate::mcp::sample_mail() && std::env::var_os("NIMBRA_WIDGETS").is_none())
    {
        return;
    }
    let Some(path) = crate::folders::data_file(SOCKET) else {
        return;
    };
    std::thread::spawn(move || {
        let listener = match crate::mcp::peer::listen_privately(&path) {
            Ok(listener) => listener,
            Err(error) => {
                eprintln!("nimbra: no desktop widgets: {error:#}");
                return;
            }
        };
        end_old_ones();
        Kind::ALL.into_iter().for_each(draw_again);
        for stream in listener.incoming() {
            let Ok(stream) = stream else {
                // Out of file descriptors, say: not tried again without a pause.
                std::thread::sleep(Duration::from_secs(1));
                continue;
            };
            if !crate::mcp::peer::signed_as(&stream, IDENTIFIER) {
                eprintln!("nimbra: refused a program that is not Nimbra's widgets");
                continue;
            }
            std::thread::spawn(move || answer(stream, ask_the_app, tell_the_app));
        }
    });
}

/// Ends the widgets' program if it is running: macOS starts it again to draw them. It outlives
/// an update, which puts the new one in its place, and macOS then refuses all it draws
/// ("Bundle version did not match"), so the widgets would stay as they were.
fn end_old_ones() {
    let _ = std::process::Command::new("/usr/bin/pkill")
        .args(["-x", "NimbraWidgets"])
        .status();
}

/// A part of the app's bundle, by its path in `Contents`, if this build has it.
fn bundled(part: &str) -> Option<std::path::PathBuf> {
    let program = std::env::current_exe().ok()?;
    let part = program.parent()?.parent()?.join(part);
    part.exists().then_some(part)
}

/// Has the main thread work out what `kind` shows (`Nimbra::widget_asked`).
fn ask_the_app(kind: Kind, answer: SyncSender<Content>) {
    integration::post(Event::WidgetAsked { kind, answer });
}

/// Has the main thread do what a button says (`Nimbra::widget_pressed`).
fn tell_the_app(press: Press, link: String, answer: SyncSender<()>) {
    integration::post(Event::WidgetPressed {
        press,
        link,
        answer,
    });
}

/// Reads which widget is on the other end, a line, and writes what it shows, as JSON. For a
/// button, an empty object once the app has taken it: macOS then draws the widget again.
fn answer(
    mut stream: UnixStream,
    ask: impl FnOnce(Kind, SyncSender<Content>),
    tell: impl FnOnce(Press, String, SyncSender<()>),
) {
    let _ = stream.set_read_timeout(Some(PATIENCE));
    let _ = stream.set_write_timeout(Some(PATIENCE));
    let kind = match said(&mut stream) {
        Some(Said::Show(kind)) => kind,
        Some(Said::Pressed(press, link)) => {
            let (sender, taken) = sync_channel(1);
            tell(press, link, sender);
            if taken.recv_timeout(PATIENCE).is_ok() {
                let _ = stream.write_all(b"{}");
            }
            return;
        }
        None => return,
    };
    let (sender, content) = sync_channel(1);
    ask(kind, sender);
    if let Ok(content) = content.recv_timeout(PATIENCE)
        && let Ok(json) = serde_json::to_vec(&content)
    {
        let _ = stream.write_all(&json);
    }
}

fn said(stream: &mut impl Read) -> Option<Said> {
    let mut line = Vec::new();
    BufReader::new(stream.take(LINE))
        .read_until(b'\n', &mut line)
        .ok()?;
    Said::read(std::str::from_utf8(line.strip_suffix(b"\n")?).ok()?)
}

/// Asks macOS to draw the widgets of this kind again: it starts them, and they ask the app.
/// With none on the desktop, the app is told instead (`Event::WidgetGone`). Nothing in a
/// build with no widgets (`cargo run`).
///
/// `WidgetCenter` is Swift alone, so a small library beside the app calls it
/// (`macos/Widgets/Reload.swift`).
pub fn draw_again(kind: Kind) {
    type Gone = extern "C" fn(*const libc::c_char);
    type Reload = unsafe extern "C" fn(*const libc::c_char, Gone);

    extern "C" fn gone(kind: *const libc::c_char) {
        // SAFETY: the library calls this with the string of a kind, good for the call.
        let kind = unsafe { std::ffi::CStr::from_ptr(kind) };
        if let Some(kind) = kind.to_str().ok().and_then(Kind::named) {
            integration::post(Event::WidgetGone(kind));
        }
    }

    static RELOAD: std::sync::OnceLock<Option<Reload>> = std::sync::OnceLock::new();
    let reload = RELOAD.get_or_init(|| {
        let library = bundled("Frameworks/libNimbraWidgets.dylib")?;
        let library = std::ffi::CString::new(library.into_os_string().into_encoded_bytes()).ok()?;
        // SAFETY: Nimbra's own library, from inside its bundle and sealed by its signature,
        // never closed; the symbol is the function `Reload.swift` exports with this type.
        unsafe {
            let library = libc::dlopen(library.as_ptr(), libc::RTLD_NOW | libc::RTLD_LOCAL);
            if library.is_null() {
                return None;
            }
            let symbol = libc::dlsym(library, c"nimbra_reload_widgets".as_ptr());
            (!symbol.is_null()).then(|| std::mem::transmute::<*mut libc::c_void, Reload>(symbol))
        }
    });
    let (Some(reload), Ok(name)) = (reload, std::ffi::CString::new(kind.name())) else {
        return;
    };
    // SAFETY: the string lives through the call, which copies it.
    unsafe { reload(name.as_ptr(), gone) }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn told(line: &str) -> String {
        let (app, mut widget) = UnixStream::pair().expect("a pair of sockets");
        widget.write_all(line.as_bytes()).unwrap();
        widget.shutdown(std::net::Shutdown::Write).unwrap();
        let show = |kind: Kind, sender: SyncSender<Content>| {
            let content = Content {
                title: kind.name().into(),
                ..Content::default()
            };
            sender.send(content).unwrap();
        };
        answer(app, show, |press, link, taken| {
            assert_eq!((press, link.as_str()), (Press::Done, "nimbra://inbox/a"));
            taken.send(()).unwrap();
        });
        let mut json = String::new();
        widget.read_to_string(&mut json).unwrap();
        json
    }

    #[test]
    fn each_widget_is_told_what_it_asked_for() {
        for kind in Kind::ALL {
            let json: serde_json::Value =
                serde_json::from_str(&told(&format!("{}\n", kind.name()))).unwrap();
            assert_eq!(json["title"], kind.name());
        }
    }

    #[test]
    fn anything_else_is_told_nothing() {
        for line in [
            "",
            "\n",
            "inbox",
            "mail\n",
            "inbox please, all of it\n",
            "trash nimbra://inbox/a\n",
            "done nimbra://inbox/a",
        ] {
            assert_eq!(told(line), "", "{line:?}");
        }
    }

    #[test]
    fn a_button_is_answered_once_the_app_has_taken_it() {
        assert_eq!(told("done nimbra://inbox/a\n"), "{}");
    }
}
