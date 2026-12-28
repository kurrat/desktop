//! What a desktop widget shows, as the app works it out (`app::widget_content`): for the
//! Mac's widgets (`widgets`) and those on the Windows desktop (`desktop_widget`).

use serde::Serialize;

/// Which widget asks: its `kind` in `macos/Widgets`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    Unread,
    Accounts,
    Inbox,
}

impl Kind {
    pub const ALL: [Kind; 3] = [Kind::Unread, Kind::Accounts, Kind::Inbox];

    #[cfg_attr(target_os = "windows", allow(dead_code))]
    pub fn name(self) -> &'static str {
        match self {
            Kind::Unread => "unread",
            Kind::Accounts => "accounts",
            Kind::Inbox => "inbox",
        }
    }

    #[cfg(target_os = "macos")]
    pub(crate) fn named(name: &str) -> Option<Kind> {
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
    #[cfg(target_os = "macos")]
    pub(crate) fn named(name: &str) -> Option<Press> {
        match name {
            "done" => Some(Press::Done),
            "undo" => Some(Press::Undo),
            _ => None,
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
    /// Windows: how many conversations wait in Gatekeeper, in words ("2 waiting in
    /// Gatekeeper"), which the inbox leaves out. Nothing for none. Not told to the Mac's
    /// widgets, which have no line for it.
    #[cfg(target_os = "windows")]
    pub waiting: String,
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
