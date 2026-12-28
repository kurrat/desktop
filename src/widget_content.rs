//! What each desktop widget shows (`widgets`), worked out from the app's own numbers and
//! lists: the count is the Dock badge's, and the conversations are the inboxes' as kept on
//! this Mac. Like the badge, they leave out muted accounts and those of a Space kept off it.
//!
//! A conversation leaves the Inbox widget as its button is pressed. What the button does is
//! held for a few seconds (`widget_pressed`), so that Undo only has to let go of it: once an
//! archived conversation has moved on the server, bringing it back can fail.

use super::*;
use crate::integration::NoteAction;
use crate::widget_kinds::{Account, Content, Conversation, Group, Kind, List, Press, Pressed};
use nimbra_core::mailstore::MailStore;
use nimbra_core::settings::BadgeCount;
use std::sync::mpsc::SyncSender;

/// The most conversations a widget has room for: a large one's.
const CONVERSATIONS: usize = 6;
/// The most accounts a large one has room for with conversations under each. They take the
/// place of a conversation when others are named below them.
const GROUPS: usize = 3;

/// How long Undo is offered, and how long what the button does is held: longer, as macOS may be
/// a little late to take Undo off.
const SAID_FOR: Duration = Duration::from_secs(6);
const HELD_FOR: Duration = Duration::from_secs(8);

/// How long the app settles before the widgets are looked at again, so that a burst of
/// changes (a check, a few conversations archived) has them drawn once.
const SETTLE: Duration = Duration::from_secs(1);

/// The link to every account's mail, to one account's inbox with its id after it, and to a
/// conversation there with `?thread=` and the conversation's.
const INBOX_LINK: &str = "nimbra://inbox";
/// What ends the link to a conversation that is to be replied to.
const REPLIES: &str = "&reply";

/// How many times (`accounts::OPENING_LOOK`) a widget that asks as Nimbra opens waits for the
/// accounts: 3 seconds, within its own patience.
const LOOKS: usize = 30;

/// The widgets on the desktop: those that asked since Nimbra opened, until macOS says none of
/// the kind is left (`widget_gone`).
#[derive(Default)]
pub(super) struct Widgets {
    /// What each was told last. Nothing yet for one whose first answer is being worked out.
    pub(super) told: HashMap<Kind, Option<Told>>,
    /// How many answers were begun, which orders them.
    begun: u64,
    /// Whether they are being compared with the app (`follow_widgets`), and whether it
    /// changed since the comparison under way read it.
    pub(super) followed: bool,
    changed: bool,
    /// The conversations the Inbox widget was last told: the only ones its buttons act on.
    pub(super) rows: Vec<Mail>,
    /// When the newest conversation each account had there came, by id, also once it is done:
    /// an account keeps its place in the widget until new mail comes.
    newest: HashMap<String, i64>,
    /// The button pressed last, until it is carried out, and how many ever were, which names it.
    held: Option<Held>,
    presses: u64,
}

/// A button pressed on a conversation, until it is carried out or undone.
#[derive(Clone)]
struct Held {
    serial: u64,
    mail: Mail,
    account: String,
    thread: String,
    since: std::time::Instant,
}

impl Held {
    fn is(&self, account: &str, thread: Option<&str>) -> bool {
        self.account == account && thread == Some(self.thread.as_str())
    }

    /// What the widget says of it, for as long as it offers Undo.
    fn pressed(&self) -> Option<Pressed> {
        let left = SAID_FOR.checked_sub(self.since.elapsed())?;
        let row = conversation(&self.mail, &self.account);
        Some(Pressed {
            said: t!("reading-done").to_string(),
            sender: row.sender,
            link: row.link,
            after: left.as_millis() as u64,
        })
    }
}

pub(super) struct Told {
    begun: u64,
    pub(super) content: Content,
}

impl Widgets {
    /// The Inbox widget is told these conversations.
    pub(super) fn listed(&mut self, rows: Vec<Mail>) {
        note_newest(&mut self.newest, &rows);
        self.rows = rows;
    }

    /// Keeps `content` as what the widget shows, unless an answer begun later was already
    /// kept: that one says what the app has now.
    pub(super) fn keep(&mut self, kind: Kind, begun: u64, content: Content) -> Content {
        let newer = |told: &&Option<Told>| told.as_ref().is_some_and(|told| told.begun > begun);
        if let Some(Some(told)) = self.told.get(&kind).filter(newer) {
            return told.content.clone();
        }
        let told = Told {
            begun,
            content: content.clone(),
        };
        self.told.insert(kind, Some(told));
        content
    }

    /// Whether the widgets of this kind were last told something else, and before `content`
    /// was begun. Undo going by itself is no difference (`Content::settled`).
    pub(super) fn outdated(&self, kind: Kind, begun: u64, content: &Content) -> bool {
        matches!(self.told.get(&kind), Some(Some(told)) if told.begun < begun && told.content.settled() != content.settled())
    }
}

/// What a widget shows, with the inboxes still to be read for its conversations.
struct Draft {
    begun: u64,
    content: Content,
    inboxes: Vec<KeptInbox>,
    /// The sample's inbox, newest first, in place of `inboxes`.
    sample: Vec<Mail>,
    /// The accounts by id, when there are several to tell apart.
    accounts: HashMap<String, Account>,
    newest: HashMap<String, i64>,
    held: Option<Held>,
}

/// An account's inbox as kept on this Mac, for reading away from the main thread.
struct KeptInbox {
    account: String,
    db: Arc<MailStore>,
    store: Arc<crate::store::Store>,
    messages: bool,
}

impl Nimbra {
    /// A widget asks what to show: it is on the desktop, so it is followed from now on.
    /// Asked as Nimbra opens, it is answered once the accounts are open, not with no mail.
    /// One with no `answer` to wait for (Windows) is drawn again with what it shows.
    pub(super) fn widget_asked(
        &mut self,
        kind: Kind,
        answer: Option<SyncSender<Content>>,
        cx: &mut Context<Self>,
    ) {
        let first = self.widgets.told.is_empty();
        self.widgets.told.entry(kind).or_default();
        // They show the badge's number, so it is kept up even with the badge off.
        if first {
            self.badge_changed(cx);
        }
        cx.spawn(async move |this, cx| {
            for _ in 0..LOOKS {
                if !this.read_with(cx, |this, _| this.accounts_opening())? {
                    break;
                }
                cx.background_executor().timer(accounts::OPENING_LOOK).await;
            }
            let draft = this.update(cx, |this, _| this.widget_draft(kind))?;
            let begun = draft.begun;
            let (content, rows) = cx.background_spawn(async move { draft.finish() }).await;
            this.update(cx, |this, cx| {
                if kind == Kind::Inbox {
                    this.widgets.listed(rows);
                }
                let outdated = this.widgets.outdated(kind, begun, &content);
                let content = this.widgets.keep(kind, begun, content);
                // It gave up waiting and shows what it did before, or another of its kind
                // does: drawn again.
                let told = answer.is_some_and(|answer| answer.send(content).is_ok());
                if !told || outdated {
                    this.draw_widget_again(kind, cx);
                }
            })
        })
        .detach();
    }

    /// The last widget of this kind was taken off the desktop.
    pub(super) fn widget_gone(&mut self, kind: Kind) {
        self.widgets.told.remove(&kind);
    }

    /// Whether a widget shows the badge's number, so that it is counted with the badge off.
    pub(super) fn widgets_count(&self) -> bool {
        !self.widgets.told.is_empty()
    }

    /// Something changed in the app: once it settles, the widgets that would now show
    /// something else are drawn again. Nothing while none has asked.
    pub(super) fn follow_widgets(&mut self, cx: &mut Context<Self>) {
        if self.widgets.told.is_empty() {
            return;
        }
        self.widgets.changed = true;
        if std::mem::replace(&mut self.widgets.followed, true) {
            return;
        }
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(SETTLE).await;
                let Ok(drafts) = this.update(cx, |this, _| {
                    this.widgets.changed = false;
                    let told = this.widgets.told.iter();
                    let kinds: Vec<Kind> = told
                        .filter_map(|(kind, told)| told.is_some().then_some(*kind))
                        .collect();
                    kinds
                        .into_iter()
                        .map(|kind| (kind, this.widget_draft(kind)))
                        .collect::<Vec<_>>()
                }) else {
                    return;
                };
                let now: Vec<(Kind, u64, (Content, Vec<Mail>))> = cx
                    .background_spawn(async move {
                        drafts
                            .into_iter()
                            .map(|(kind, draft)| (kind, draft.begun, draft.finish()))
                            .collect()
                    })
                    .await;
                let again = this.update(cx, |this, cx| {
                    for (kind, begun, (content, rows)) in now {
                        if kind == Kind::Inbox {
                            this.widgets.listed(rows);
                        }
                        this.widget_compared(kind, begun, content, cx);
                    }
                    this.widgets.followed = this.widgets.changed;
                    this.widgets.changed
                });
                if !again.unwrap_or(false) {
                    return;
                }
            }
        })
        .detach();
    }

    /// What a widget would be told now: when it was told something else, it is drawn again.
    fn widget_compared(&mut self, kind: Kind, begun: u64, content: Content, cx: &mut App) {
        if self.widgets.outdated(kind, begun, &content) {
            self.widgets.keep(kind, begun, content);
            self.draw_widget_again(kind, cx);
        }
    }

    /// A widget's link: Nimbra in front, on the inbox of the account it names, and with the
    /// conversation it names open, as by a click on its notification, and a reply to it begun
    /// where it says so. False for any other.
    pub(super) fn open_inbox_link(&mut self, link: &str, cx: &mut Context<Self>) -> bool {
        let Some((rest, thread)) = named_in(link) else {
            return false;
        };
        let replies = link.ends_with(REPLIES);
        let known = rest
            .strip_prefix('/')
            .filter(|id| self.settings.on_accounts().any(|account| account.id == *id));
        if let (Some(id), Some(thread)) = (known, &thread) {
            // A message being written stays the one that is.
            let replies = replies && self.compose.is_none();
            self.reply_when_open = replies.then(|| (id.to_string(), thread.clone()));
            self.open_thread(format!("acct:{id}:{thread}"), cx);
        // A message being written is left alone, as `open_thread` does.
        } else if let Some(id) = known
            && self.compose.is_none()
        {
            if self.open_sample_thread(id, "more", cx) {
                self.select_mailbox_now(View::Inbox, cx);
            } else {
                self.open_inbox_of(id, cx);
            }
        }
        rest.is_empty() || known.is_some()
    }

    /// A button of the Inbox widget, on the conversation `link` opens. It leaves the widget at
    /// once, and is done a little later, for Undo to let go of it (`HELD_FOR`), or as another
    /// button is pressed.
    pub(super) fn widget_pressed(&mut self, press: Press, link: &str, cx: &mut Context<Self>) {
        let Some((account, Some(thread))) = named_in(link) else {
            return;
        };
        let account = account.trim_start_matches('/').to_string();
        let held = self.widgets.held.as_ref();
        let already = held.is_some_and(|held| held.is(&account, Some(&thread)));
        if press == Press::Undo {
            if already {
                self.widgets.held = None;
                cx.notify();
            }
            return;
        }
        let mut rows = self.widgets.rows.iter();
        let row = rows.find(|m| self.account_of(m) == account && m.id.as_ref() == Some(&thread));
        let (false, Some(mail)) = (already, row.cloned()) else {
            return;
        };
        // Undo is for the last one.
        self.carry_out_presses(cx);
        self.widgets.presses += 1;
        let serial = self.widgets.presses;
        self.widgets.held = Some(Held {
            serial,
            mail,
            account,
            thread,
            since: std::time::Instant::now(),
        });
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(HELD_FOR).await;
            this.update(cx, |this, cx| {
                let held = this.widgets.held.as_ref();
                if held.is_some_and(|held| held.serial == serial) {
                    this.carry_out_presses(cx);
                }
            })
        })
        .detach();
        cx.notify();
    }

    /// The button still held, done now: another was pressed, or Nimbra is quitting.
    pub(super) fn carry_out_presses(&mut self, cx: &mut Context<Self>) {
        if let Some(held) = self.widgets.held.take() {
            self.carry_out(held, cx);
        }
    }

    /// Does what a button said, in the background: the window stays where it was.
    fn carry_out(&mut self, held: Held, cx: &mut Context<Self>) {
        let Held {
            mail,
            account,
            thread,
            ..
        } = held;
        if self.is_demo() {
            if let Some(row) = sample_spaces::sample_row(&thread).filter(|&row| !self.done[row]) {
                self.remove_quietly(row, mail::Change::Archive, cx);
            }
            return;
        }
        let listed = (0..self.mails.len()).find(|&row| {
            self.mails[row].matches_copy(&self.account_id, &account, &thread) && !self.done[row]
        });
        let listed = listed.filter(|row| self.visible().contains(row));
        let connected = self.client_for(Some(&account)).is_some();
        match listed {
            _ if !connected => {
                self.answer_notification(Some(account), thread, NoteAction::Archive, cx)
            }
            Some(row) if self.done_change() == Some(mail::Change::Archive) => {
                self.remove_quietly(row, mail::Change::Archive, cx);
            }
            _ => self.change_with_copies(&mail, mail::Change::Archive, cx),
        }
    }

    /// The accounts the widgets show: those the badge counts, so none that is signed out.
    fn widget_accounts(&self) -> Vec<&crate::settings::AccountRef> {
        self.settings
            .on_accounts()
            .filter(|account| !system_events::off_badge(&self.settings, &account.id))
            .filter(|account| self.is_demo() || self.client_for(Some(&account.id)).is_some())
            .collect()
    }

    fn widget_draft(&mut self, kind: Kind) -> Draft {
        self.widgets.begun += 1;
        let begun = self.widgets.begun;
        // What a button was pressed on is done as far as the widgets go.
        let accounts = self.widget_accounts();
        let held = accounts.iter().map(|account| self.held_unread(&account.id));
        let unread = self.badge_count().saturating_sub(held.sum());
        let mut content = Content::default();
        let mut inboxes = Vec::new();
        let mut sample = Vec::new();
        let mut several = HashMap::new();
        match kind {
            Kind::Unread => {
                content.count = count(unread);
                content.caption = t!("widgets-unread").to_string();
                let mut shown = self.widget_account_rows(&accounts);
                shown.retain(|account| account.unread);
                content.accounts = shown;
            }
            Kind::Accounts => {
                content.title = t!("widgets-accounts").to_string();
                content.accounts = self.widget_account_rows(&accounts);
            }
            Kind::Inbox => {
                content.title = t!("widgets-inbox").to_string();
                content.empty = t!("list-inbox-zero").to_string();
                content.unread = t!("list-row-unread-a11y").to_string();
                content.done = t!("reading-done").to_string();
                content.reply = t!("compose-reply").to_string();
                content.undo = t!("actions-menu-undo").to_string();
                if unread > 0 {
                    content.caption = t!("widgets-unread-count", count = unread).to_string();
                }
                #[cfg(target_os = "windows")]
                {
                    let waiting: usize = accounts
                        .iter()
                        .map(|account| self.waiting_from(&account.id).len())
                        .sum();
                    if waiting > 0 {
                        content.waiting = t!("widgets-gatekeeper", n = waiting).to_string();
                    }
                }
                if accounts.len() > 1 {
                    let ids = accounts.iter().map(|account| account.id.clone());
                    several = ids.zip(self.widget_account_rows(&accounts)).collect();
                }
                content.pressed = self.widgets.held.as_ref().and_then(Held::pressed);
                if self.is_demo() {
                    sample = self.sample_inbox(&accounts);
                } else {
                    inboxes = accounts
                        .iter()
                        .filter_map(|account| self.kept_inbox(&account.id))
                        .collect();
                }
            }
        }
        Draft {
            begun,
            content,
            inboxes,
            sample,
            accounts: several,
            newest: self.widgets.newest.clone(),
            held: self.widgets.held.clone(),
        }
    }

    /// How many of the account's unread conversations have a button held: at most those
    /// counted, as its count may not be known yet.
    fn held_unread(&self, account: &str) -> u32 {
        let held = self.widgets.held.iter();
        let held = held.filter(|held| held.account == account && held.mail.unread);
        (held.count() as u32).min(self.inbox_unread_of(account))
    }

    fn widget_account_rows(&self, accounts: &[&crate::settings::AccountRef]) -> Vec<Account> {
        let names = accounts
            .iter()
            .map(|account| (account.shown_name(), account.email.as_str()));
        let names = short_names(&names.collect::<Vec<_>>());
        let rows = accounts.iter().zip(names);
        rows.map(|(account, names)| self.widget_account(account, names))
            .collect()
    }

    fn widget_account(
        &self,
        account: &crate::settings::AccountRef,
        (short, letter): (String, String),
    ) -> Account {
        let elsewhere = match self.settings.badge_count {
            BadgeCount::AllFolders => self.unread_elsewhere.get(&account.id).copied(),
            BadgeCount::Inbox => None,
        };
        let unread = self
            .inbox_unread_of(&account.id)
            .saturating_add(elsewhere.unwrap_or(0))
            .saturating_sub(self.held_unread(&account.id));
        Account {
            name: account.shown_name().to_string(),
            short,
            letter,
            count: count(unread),
            unread: unread > 0,
            color: self.account_color(&account.id).map(String::from),
            link: inbox_link(&account.id),
        }
    }

    fn kept_inbox(&self, account: &str) -> Option<KeptInbox> {
        Some(KeptInbox {
            account: account.to_string(),
            db: self.db_of(account)?,
            store: self.store_of(account)?,
            messages: self.messages_in(View::Inbox)
                && self
                    .client_for(Some(account))
                    .is_some_and(|client| client.lists_messages()),
        })
    }

    /// The sample's inbox, newest first, each with the thread its link names, if it has one.
    fn sample_inbox(&self, accounts: &[&crate::settings::AccountRef]) -> Vec<Mail> {
        let mut rows: Vec<Mail> = (0..self.mails.len())
            .filter(|&i| self.in_sample_inbox(i) && !self.done[i])
            .map(|i| {
                let mut mail = self.mails[i].clone();
                mail.account = Some(self.account_of(&mail).to_string());
                mail.id = self
                    .sample_with_spaces()
                    .then(|| sample_spaces::sample_thread(i));
                mail
            })
            .filter(|mail| {
                accounts.is_empty()
                    || accounts
                        .iter()
                        .any(|shown| Some(&shown.id) == mail.account.as_ref())
            })
            .collect();
        rows.sort_by_key(|mail| std::cmp::Reverse(mail.timestamp_ms));
        rows
    }
}

impl Draft {
    /// The content, with the newest conversations of its inboxes but the one whose button was
    /// pressed, and those conversations. Blocking (disk).
    fn finish(self) -> (Content, Vec<Mail>) {
        let mut content = self.content;
        let mut mails = self.sample;
        for inbox in &self.inboxes {
            mails.extend(inbox.newest(CONVERSATIONS + 1));
        }
        if !self.inboxes.is_empty() {
            mails.sort_by_key(|mail| std::cmp::Reverse(mail.timestamp_ms));
        }
        if let Some(held) = &self.held {
            mails.retain(|mail| {
                let account = mail.account.as_deref().unwrap_or_default();
                !held.is(account, mail.id.as_deref())
            });
        }
        let rows = mails.iter().map(|mail| {
            let account = mail.account.as_deref().unwrap_or_default();
            let mut row = conversation(mail, account);
            row.account = self.accounts.get(account).cloned();
            row
        });
        let rows: Vec<Conversation> = rows.collect();
        let mut newest = self.newest;
        note_newest(&mut newest, &mails);
        let mut accounts: Vec<(&String, &Account)> = self.accounts.iter().collect();
        accounts.sort_by_key(|(id, _)| (std::cmp::Reverse(newest.get(*id)), *id));
        let accounts: Vec<&Account> = accounts.into_iter().map(|(_, account)| account).collect();
        content.list = arranged(&rows, &accounts);
        let grouped = content.list.groups.iter();
        let grouped = grouped.flat_map(|group| &group.conversations);
        let shown = content.list.conversations.iter().chain(grouped);
        let shown: HashSet<&str> = shown.map(|row| row.link.as_str()).collect();
        let rows = mails.into_iter().zip(&rows);
        let rows = rows.filter(|(_, row)| shown.contains(row.link.as_str()));
        let mails = rows.map(|(mail, _)| mail).collect();
        (content, mails)
    }
}

/// Keeps when the newest of these conversations came in each account, unless a newer one did.
fn note_newest(newest: &mut HashMap<String, i64>, mails: &[Mail]) {
    for mail in mails {
        if let Some(account) = &mail.account {
            let came = newest.entry(account.clone()).or_insert(mail.timestamp_ms);
            *came = mail.timestamp_ms.max(*came);
        }
    }
}

/// The list of these conversations, newest first. `accounts` are those to tell apart, in the
/// order they are shown: none with only one.
fn arranged(rows: &[Conversation], accounts: &[&Account]) -> List {
    let conversations = rows.iter().take(CONVERSATIONS).cloned().collect();
    if accounts.is_empty() {
        return List {
            conversations,
            ..List::default()
        };
    }
    let mut inboxes: Vec<(&Account, Vec<&Conversation>)> = Vec::new();
    for account in accounts {
        let of = |row: &&Conversation| {
            let its = row.account.as_ref();
            its.is_some_and(|its| its.link == account.link)
        };
        let theirs: Vec<&Conversation> = rows.iter().filter(of).collect();
        if !theirs.is_empty() {
            inboxes.push((account, theirs));
        }
    }
    inboxes.truncate(GROUPS);
    let mut rest: Vec<Account> = accounts
        .iter()
        .filter(|account| account.unread)
        .filter(|account| inboxes.iter().all(|(of, _)| of.link != account.link))
        .map(|account| (*account).clone())
        .collect();
    rest.sort_by(|a, b| a.short.cmp(&b.short));
    // A conversation each, then another each, for as long as there is room.
    let full = inboxes.len() == GROUPS && !rest.is_empty();
    let mut room = CONVERSATIONS - usize::from(full);
    let mut taken = vec![0; inboxes.len()];
    for place in 0..CONVERSATIONS {
        for (taken, (_, rows)) in taken.iter_mut().zip(&inboxes) {
            if room > 0 && rows.len() > place {
                *taken += 1;
                room -= 1;
            }
        }
    }
    let groups = inboxes.into_iter().zip(taken);
    List {
        conversations,
        groups: groups
            .map(|((account, rows), taken)| Group {
                account: account.clone(),
                conversations: rows.into_iter().take(taken).cloned().collect(),
            })
            .collect(),
        rest,
    }
}

impl KeptInbox {
    /// Its newest conversations, without what the account blocks: past a page of nothing
    /// else, the next one is read. Blocking (disk).
    fn newest(&self, room: usize) -> Vec<Mail> {
        let mut newest = Vec::new();
        let mut cursor = None;
        while let Ok(page) =
            self.db
                .page_of(View::Inbox, None, cursor.as_deref(), room, self.messages)
        {
            let mut mails: Vec<Mail> = page
                .rows
                .into_iter()
                .map(|row| kept::kept_mail(row, Some(&self.account)))
                .collect();
            let read = mails.len();
            mailbox::screened(Some(&self.store), View::Inbox, &mut mails);
            newest.append(&mut mails);
            cursor = page.cursor;
            if newest.len() >= room || read < room || cursor.is_none() {
                break;
            }
        }
        newest
    }
}

fn conversation(mail: &Mail, account: &str) -> Conversation {
    let mut link = inbox_link(account);
    if let Some(thread) = &mail.id {
        link.push_str("?thread=");
        link.extend(url::form_urlencoded::byte_serialize(thread.as_bytes()));
    }
    let (top, bottom) = mail.tone.stops();
    Conversation {
        sender: mail.shown_sender(false).to_string(),
        subject: mail.shown_subject().to_string(),
        time: mail.time.to_string(),
        unread: mail.unread,
        initials: mail.initials.to_string(),
        tone: [top, bottom].map(|rgb| format!("#{rgb:06x}")),
        reply: format!("{link}{REPLIES}"),
        link,
        acts: mail.id.is_some(),
        account: None,
    }
}

/// What a widget's link names: the account, after a `/`, and the conversation. None for any
/// other link.
fn named_in(link: &str) -> Option<(&str, Option<String>)> {
    let rest = link.strip_prefix(INBOX_LINK)?;
    let (rest, query) = rest.split_once('?').unwrap_or((rest, ""));
    let thread = url::form_urlencoded::parse(query.as_bytes())
        .find_map(|(key, thread)| (key == "thread").then(|| thread.into_owned()));
    Some((rest, thread))
}

/// A short name and a letter for each account, from the name it is shown by and its address:
/// the user's own name for it, else who it is with ("Gmail", "Northwind"). Several with the
/// same one are "ana@northwind" and "press@northwind", with their address's first letter, and
/// go by the whole address where even that is the same.
pub(super) fn short_names(accounts: &[(&str, &str)]) -> Vec<(String, String)> {
    let letter = |name: &str| {
        let first = name.chars().find(|c| c.is_alphanumeric());
        first.map_or_else(String::new, |c| c.to_uppercase().to_string())
    };
    let several =
        |names: &[String], name: &String| names.iter().filter(|other| *other == name).count() > 1;
    let with: Vec<String> = accounts
        .iter()
        .map(|(name, email)| match name.eq_ignore_ascii_case(email) {
            true => host_name(email),
            false => name.to_string(),
        })
        .collect();
    let longer: Vec<String> = accounts
        .iter()
        .map(|(_, email)| {
            let local = email.split('@').next().unwrap_or(email);
            format!("{local}@{}", host_name(email).to_lowercase())
        })
        .collect();
    let all = accounts.iter().zip(with.iter().zip(&longer));
    all.map(|((_, email), (name, long))| {
        if !several(&with, name) {
            (name.clone(), letter(name))
        } else if !several(&longer, long) {
            (long.clone(), letter(email))
        } else {
            (email.to_string(), letter(email))
        }
    })
    .collect()
}

/// Who an address is with, as people say it: "Gmail", or its domain's own name.
fn host_name(email: &str) -> String {
    let domain = email.rsplit('@').next().unwrap_or(email).to_lowercase();
    match domain.as_str() {
        "gmail.com" | "googlemail.com" => return "Gmail".into(),
        "icloud.com" | "me.com" | "mac.com" => return "iCloud".into(),
        _ => {}
    }
    let parts: Vec<&str> = domain.split('.').collect();
    let name = match parts[..] {
        // "northwind.co.uk"
        [
            ..,
            name,
            "co" | "com" | "org" | "net" | "ac" | "gov",
            country,
        ] if country.len() == 2 => name,
        [.., name, _] => name,
        _ => domain.as_str(),
    };
    let mut chars = name.chars();
    chars.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(chars).collect()
    })
}

impl Nimbra {
    /// Has the widgets of this kind drawn again. On a Mac macOS is asked to
    /// (`widgets::draw_again`), away from the main thread, and they ask the app in turn; on
    /// Windows the one on the desktop is the app's own window, and is given what it shows.
    fn draw_widget_again(&self, kind: Kind, cx: &mut App) {
        #[cfg(target_os = "macos")]
        cx.background_spawn(async move { crate::widgets::draw_again(kind) })
            .detach();
        #[cfg(target_os = "windows")]
        if let Some(Some(told)) = self.widgets.told.get(&kind) {
            crate::desktop_widget::show(kind, told.content.clone(), cx);
        }
    }

    /// A widget on the Windows desktop opened (`desktop_widget`): it is followed, and given
    /// what it shows once that is worked out.
    #[cfg(target_os = "windows")]
    pub fn desktop_widget_opened(&mut self, kind: Kind, cx: &mut Context<Self>) {
        self.widget_asked(kind, None, cx);
    }

    /// A widget on the Windows desktop closed.
    #[cfg(target_os = "windows")]
    pub fn desktop_widget_closed(&mut self, kind: Kind) {
        self.widget_gone(kind);
    }

    /// A button of the Inbox widget on the Windows desktop (`widget_pressed`). The widget
    /// has taken the conversation off its list already, and is told what the list is once
    /// the app settles.
    #[cfg(target_os = "windows")]
    pub fn desktop_widget_pressed(&mut self, press: Press, link: &str, cx: &mut Context<Self>) {
        self.widget_pressed(press, link, cx);
        cx.notify();
    }

    /// A click in a widget on the Windows desktop: Nimbra in front, on what the link names.
    #[cfg(target_os = "windows")]
    pub fn open_desktop_widget_link(&mut self, link: &str, cx: &mut Context<Self>) {
        if link == crate::desktop_widget::GATEKEEPER_LINK {
            self.open_gatekeeper_from_widget(cx);
        } else {
            self.open_inbox_link(link, cx);
        }
    }

    /// Gatekeeper, as the sidebar opens it: every account's with All inboxes, else the
    /// shown account's, or the first one's that has someone waiting when it has nobody. A
    /// message being written is left alone, as `open_inbox_link` does.
    #[cfg(target_os = "windows")]
    fn open_gatekeeper_from_widget(&mut self, cx: &mut Context<Self>) {
        if self.compose.is_some() {
            return;
        }
        let every = self.every_mode();
        if !every && self.waiting_from(&self.account_id).is_empty() {
            let other = self
                .widget_accounts()
                .into_iter()
                .find(|account| !self.waiting_from(&account.id).is_empty())
                .map(|account| account.id.clone());
            if let Some(id) = other {
                self.show_space_of(&id, cx);
                self.switch_account(id, cx);
            }
        }
        let view = if every {
            View::every(View::Screener)
        } else {
            View::Screener
        };
        self.select_mailbox_now(view, cx);
    }
}

fn inbox_link(account: &str) -> String {
    format!("{INBOX_LINK}/{account}")
}

/// A count as the Dock badge writes it, and "0" for none.
fn count(unread: u32) -> String {
    match unread {
        0 => "0".to_string(),
        unread => crate::system::badge_label(unread),
    }
}
