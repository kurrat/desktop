//! What the desktop widgets are told, in the whole app on test accounts.

use super::app_tests::{launched_with, server_with};
use super::*;
use crate::widget_kinds::{Content, Kind, List, Press};
use nimbra_core::testing::Fake;

/// What a widget is told when it asks.
fn told(nimbra: &Entity<Nimbra>, cx: &mut gpui::VisualTestContext, kind: Kind) -> Content {
    let (answer, content) = std::sync::mpsc::sync_channel(1);
    nimbra.update(cx, |n, cx| n.widget_asked(kind, Some(answer), cx));
    cx.run_until_parked();
    content.try_recv().expect("the app answers")
}

/// What the app last had a widget draw.
fn drawn(nimbra: &Entity<Nimbra>, cx: &mut gpui::VisualTestContext, kind: Kind) -> Content {
    cx.executor().advance_clock(Duration::from_secs(2));
    cx.run_until_parked();
    nimbra.read_with(cx, |n, _| {
        let told = n.widgets.told[&kind].as_ref().expect("told something");
        told.content.clone()
    })
}

/// Two accounts, each with an unread conversation `at` a second of its own.
fn two_accounts() -> [Arc<Fake>; 2] {
    let work = server_with("me@work.example", "w0");
    let home = server_with("me@home.example", "h0");
    let now = chrono::Utc::now().timestamp_millis();
    for (fake, id, at) in [(&work, "w1", now - 60_000), (&home, "h1", now - 30_000)] {
        fake.add(Fake::thread(id, &["INBOX", "UNREAD"], at));
    }
    [work, home]
}

#[test]
fn the_inbox_widget_lists_every_accounts_newest_mail_with_links_to_it() {
    let mut app = gpui::TestAppContext::single();
    let (_one, ids, nimbra, cx) = launched_with(&mut app, &two_accounts());
    let content = told(&nimbra, cx, Kind::Inbox);
    let links: Vec<&str> = content
        .list
        .conversations
        .iter()
        .map(|c| c.link.as_str())
        .collect();
    let [work, home] = [&ids[0], &ids[1]];
    assert_eq!(
        links[..2],
        [
            format!("nimbra://inbox/{home}?thread=h1"),
            format!("nimbra://inbox/{work}?thread=w1"),
        ]
    );
    assert!(content.list.conversations[0].unread);
    assert!(content.accounts.is_empty(), "only what it shows");
}

#[test]
fn the_widgets_count_what_the_badge_counts() {
    let mut app = gpui::TestAppContext::single();
    let (_one, ids, nimbra, cx) = launched_with(&mut app, &two_accounts());
    nimbra.update(cx, |n, _| n.settings.dock_badge = false);
    let badge = nimbra.read_with(cx, |n, _| n.badge_count());
    assert!(badge > 0);
    let unread = told(&nimbra, cx, Kind::Unread);
    assert_eq!(unread.count, badge.to_string());
    assert_eq!(told(&nimbra, cx, Kind::Accounts).accounts.len(), 2);
    // A muted account is in none of them.
    nimbra.update(cx, |n, cx| {
        n.settings.muted_accounts.insert(ids[1].clone());
        cx.notify();
    });
    let accounts = drawn(&nimbra, cx, Kind::Accounts).accounts;
    assert_eq!(accounts.len(), 1);
    assert_eq!(accounts[0].name, "me@work.example");
    let left = told(&nimbra, cx, Kind::Inbox).list.conversations;
    assert!(left.iter().all(|c| !c.link.contains("h1")), "{left:?}");
}

#[test]
fn a_widget_follows_what_is_done_in_the_app_once_it_has_asked() {
    let mut app = gpui::TestAppContext::single();
    let (_one, _, nimbra, cx) = launched_with(&mut app, &two_accounts());
    nimbra.update(cx, |_, cx| cx.notify());
    cx.run_until_parked();
    nimbra.read_with(cx, |n, _| {
        assert!(n.widgets.told.is_empty(), "none is on the desktop");
        assert!(!n.widgets.followed, "so none is looked at");
    });
    let before = told(&nimbra, cx, Kind::Inbox);
    assert!(
        before
            .list
            .conversations
            .iter()
            .any(|c| c.link.contains("w1"))
    );
    nimbra.update(cx, |n, cx| {
        let account = n.account_id.clone();
        let row = n.row_of("w1", &account).expect("listed");
        n.remove_quietly(row, mail::Change::Archive, cx);
    });
    let after = drawn(&nimbra, cx, Kind::Inbox);
    assert!(
        after
            .list
            .conversations
            .iter()
            .all(|c| !c.link.contains("w1")),
        "{after:?}"
    );
}

#[test]
fn a_widget_that_was_taken_away_is_no_longer_followed() {
    let mut app = gpui::TestAppContext::single();
    let (_one, _, nimbra, cx) = launched_with(&mut app, &two_accounts());
    told(&nimbra, cx, Kind::Unread);
    told(&nimbra, cx, Kind::Inbox);
    nimbra.update(cx, |n, _| {
        n.widget_gone(Kind::Inbox);
        assert!(n.widgets_count(), "another is still there");
        n.widget_gone(Kind::Unread);
        assert!(!n.widgets_count());
    });
    cx.executor().advance_clock(Duration::from_secs(2));
    cx.run_until_parked();
    nimbra.update(cx, |_, cx| cx.notify());
    cx.run_until_parked();
    assert!(!nimbra.read_with(cx, |n, _| n.widgets.followed));
}

#[test]
fn an_answer_that_comes_late_never_takes_the_place_of_a_newer_one() {
    let mut widgets = super::widget_content::Widgets::default();
    let content = |count: &str| Content {
        count: count.into(),
        ..Content::default()
    };
    assert_eq!(widgets.keep(Kind::Unread, 2, content("5")).count, "5");
    // Begun before it and slower: the widget is told the newer one.
    assert_eq!(widgets.keep(Kind::Unread, 1, content("4")).count, "5");
    assert_eq!(widgets.keep(Kind::Unread, 3, content("6")).count, "6");
}

#[test]
fn a_widget_told_something_new_has_the_others_of_its_kind_drawn_again() {
    let mut widgets = super::widget_content::Widgets::default();
    let content = |count: &str| Content {
        count: count.into(),
        ..Content::default()
    };
    assert!(
        !widgets.outdated(Kind::Inbox, 1, &content("5")),
        "the first"
    );
    widgets.keep(Kind::Inbox, 2, content("5"));
    assert!(!widgets.outdated(Kind::Inbox, 3, &content("5")), "the same");
    assert!(widgets.outdated(Kind::Inbox, 3, &content("6")));
    assert!(
        !widgets.outdated(Kind::Inbox, 1, &content("4")),
        "a late one"
    );
    assert!(
        !widgets.outdated(Kind::Unread, 3, &content("6")),
        "another kind"
    );
}

#[test]
fn a_widget_asking_as_nimbra_opens_waits_for_every_account() {
    let mut app = gpui::TestAppContext::single();
    let (_one, ids, nimbra, cx) = launched_with(&mut app, &two_accounts());
    let home = nimbra.update(cx, |n, _| {
        n.launched = std::time::Instant::now();
        n.others.remove(&ids[1]).expect("connected")
    });
    let (answer, content) = std::sync::mpsc::sync_channel(1);
    nimbra.update(cx, |n, cx| n.widget_asked(Kind::Accounts, Some(answer), cx));
    cx.executor().advance_clock(Duration::from_secs(1));
    cx.run_until_parked();
    assert!(content.try_recv().is_err(), "an account is missing");
    nimbra.update(cx, |n, _| n.others.insert(ids[1].clone(), home));
    cx.executor().advance_clock(Duration::from_secs(1));
    cx.run_until_parked();
    assert_eq!(content.try_recv().expect("the answer").accounts.len(), 2);
}

#[test]
fn an_account_that_never_opens_holds_no_widget_up_and_is_left_out() {
    let mut app = gpui::TestAppContext::single();
    let (_one, ids, nimbra, cx) = launched_with(&mut app, &two_accounts());
    nimbra.update(cx, |n, _| {
        n.launched = std::time::Instant::now();
        n.others.remove(&ids[1]);
    });
    let (answer, content) = std::sync::mpsc::sync_channel(1);
    nimbra.update(cx, |n, cx| n.widget_asked(Kind::Accounts, Some(answer), cx));
    for _ in 0..35 {
        cx.executor().advance_clock(accounts::OPENING_LOOK);
        cx.run_until_parked();
    }
    let accounts = content.try_recv().expect("the answer").accounts;
    let names: Vec<_> = accounts.iter().map(|a| a.name.as_str()).collect();
    assert_eq!(names, ["me@work.example"]);
}

#[test]
fn mail_from_blocked_senders_hides_none_that_follows_it() {
    let mut app = gpui::TestAppContext::single();
    let fake = server_with("me@work.example", "w0");
    let now = chrono::Utc::now().timestamp_millis();
    for i in 0..20 {
        let mut thread = Fake::thread(&format!("ad{i}"), &["INBOX"], now - i * 1_000);
        thread.sender_address = "ads@spam.example".into();
        thread.senders = vec![thread.sender_address.clone()];
        fake.add(thread);
    }
    fake.add(Fake::thread("w1", &["INBOX"], now - 60_000));
    let (_one, _, nimbra, cx) = launched_with(&mut app, &[fake]);
    let first = told(&nimbra, cx, Kind::Inbox).list.conversations;
    assert!(
        first.iter().all(|c| c.link.contains("thread=ad")),
        "{first:?}"
    );
    nimbra.update(cx, |n, _| {
        let store = n.store.clone().expect("open");
        assert!(crate::blocking::set(&store, "ads@spam.example", true).unwrap());
    });
    let left = told(&nimbra, cx, Kind::Inbox).list.conversations;
    assert!(left[0].link.contains("w1"), "{left:?}");
    assert!(
        left.iter().all(|c| !c.link.contains("thread=ad")),
        "{left:?}"
    );
}

#[test]
fn a_link_to_an_inbox_opens_it_only_for_an_account_of_the_users() {
    let mut app = gpui::TestAppContext::single();
    let (_one, ids, nimbra, cx) = launched_with(&mut app, &two_accounts());
    let open = |cx: &mut gpui::VisualTestContext, link: &str| {
        let taken = nimbra.update(cx, |n, cx| n.open_inbox_link(link, cx));
        cx.run_until_parked();
        assert!(nimbra.read_with(cx, |n, _| n.mailbox == View::Inbox));
        (taken, nimbra.read_with(cx, |n, _| n.account_id.clone()))
    };
    assert_eq!(open(cx, "nimbra://inbox"), (true, ids[0].clone()));
    let [work, home] = [&ids[0], &ids[1]].map(|id| format!("nimbra://inbox/{id}"));
    assert_eq!(open(cx, &home), (true, ids[1].clone()));
    // Left on another mailbox, it is still its inbox that opens.
    nimbra.update(cx, |n, cx| n.select_mailbox(View::Sent, cx));
    cx.run_until_parked();
    assert_eq!(open(cx, &work), (true, ids[0].clone()));
    assert_eq!(open(cx, &home), (true, ids[1].clone()));
    for link in [
        "nimbra://inbox/nobody",
        "nimbra://inboxes",
        "nimbra://message/%3Cw1@x.test%3E",
        "mailto:me@work.example",
    ] {
        assert_eq!(open(cx, link), (false, ids[1].clone()), "{link}");
    }
}

/// The conversation open in the reading pane.
fn open_thread(nimbra: &Entity<Nimbra>, cx: &mut gpui::VisualTestContext) -> Option<String> {
    nimbra.read_with(cx, |n, _| {
        n.opened.as_ref()?;
        n.mails.get(n.selected)?.id.clone()
    })
}

#[test]
fn a_click_on_a_conversation_opens_it_whichever_account_it_is_in() {
    let mut app = gpui::TestAppContext::single();
    let accounts = two_accounts();
    // An id as IMAP's may be: what a link has to escape.
    let odd = "INBOX/1?a&b+c d:7";
    let now = chrono::Utc::now().timestamp_millis();
    accounts[1].add(Fake::thread(odd, &["INBOX"], now));
    let (_one, _, nimbra, cx) = launched_with(&mut app, &accounts);
    let conversations = told(&nimbra, cx, Kind::Inbox).list.conversations;
    for (row, thread) in [(0, odd), (2, "w1"), (1, "h1")] {
        let link = &conversations[row].link;
        assert!(nimbra.update(cx, |n, cx| n.open_inbox_link(link, cx)));
        cx.run_until_parked();
        assert_eq!(open_thread(&nimbra, cx).as_deref(), Some(thread), "{link}");
    }
}

#[test]
fn a_click_that_opens_nimbra_opens_the_conversation_once_its_account_is_there() {
    for thread in ["w1", "h1"] {
        let mut app = gpui::TestAppContext::single();
        let (one, ids, nimbra, cx) = launched_with(&mut app, &two_accounts());
        let conversations = told(&nimbra, cx, Kind::Inbox).list.conversations;
        let clicked = conversations.iter().find(|c| c.link.ends_with(thread));
        let link = clicked.expect("listed").link.clone();
        // Closed, then opened by the click: nothing is connected or listed yet.
        let (nimbra, cx) = app.add_window_view(|_, cx| {
            let mut nimbra = Nimbra::new(cx);
            assert!(!nimbra.others.contains_key(&ids[1]));
            assert!(nimbra.open_inbox_link(&link, cx));
            nimbra
        });
        for _ in 0..10 {
            cx.executor().advance_clock(Duration::from_secs(1));
            cx.run_until_parked();
        }
        assert_eq!(open_thread(&nimbra, cx).as_deref(), Some(thread));
        drop(one);
    }
}

#[test]
fn a_link_to_an_inbox_in_another_space_goes_there_first() {
    let mut app = gpui::TestAppContext::single();
    let (_one, ids, nimbra, cx, work, home) = super::spaces_tests::launched_in_spaces(&mut app);
    nimbra.update(cx, |n, cx| {
        assert_eq!(n.settings.active_space_id(), work);
        assert!(n.open_inbox_link(&format!("nimbra://inbox/{}", ids[2]), cx));
    });
    cx.run_until_parked();
    nimbra.read_with(cx, |n, _| {
        assert_eq!(n.settings.active_space_id(), home);
        assert_eq!(n.account_id, ids[2]);
        assert!(n.mailbox == View::Inbox);
    });
}

/// Whether the conversation is in its account's inbox on the server.
fn in_inbox(fake: &Fake, thread: &str) -> bool {
    super::app_tests::has_label(fake, thread, "INBOX")
}

fn press(nimbra: &Entity<Nimbra>, cx: &mut gpui::VisualTestContext, press: Press, link: &str) {
    nimbra.update(cx, |n, cx| n.widget_pressed(press, link, cx));
    cx.run_until_parked();
}

/// Both accounts' unread mail, as counted once each has been looked at.
fn counted(nimbra: &Entity<Nimbra>, cx: &mut gpui::VisualTestContext, ids: &[String]) {
    nimbra.update(cx, |n, _| {
        for id in ids {
            n.account_unread
                .insert(id.clone(), n.inbox_unread_of(id).max(1));
        }
    });
}

/// What a large widget shows: each account with its conversations.
fn grouped(list: &List) -> Vec<(String, Vec<String>)> {
    let thread = |link: &str| link.split("thread=").last().unwrap_or_default().to_string();
    let groups = list.groups.iter();
    groups
        .map(|group| {
            let rows = group.conversations.iter();
            let rows = rows.map(|row| thread(&row.link)).collect();
            (group.account.short.clone(), rows)
        })
        .collect()
}

/// Long enough for a button to be carried out.
fn wait(cx: &mut gpui::VisualTestContext) {
    cx.executor().advance_clock(Duration::from_secs(9));
    cx.run_until_parked();
}

#[test]
fn done_in_the_widget_takes_the_conversation_off_then_archives_it_in_the_conversations_own_account()
{
    let mut app = gpui::TestAppContext::single();
    let servers = two_accounts();
    let (_one, ids, nimbra, cx) = launched_with(&mut app, &servers);
    counted(&nimbra, cx, &ids);
    let before = told(&nimbra, cx, Kind::Inbox);
    let count = told(&nimbra, cx, Kind::Unread).count;
    // Both the account shown and the other one.
    for (fake, thread) in [(&servers[0], "w1"), (&servers[1], "h1")] {
        let of = |c: &Content| {
            let row = c
                .list
                .conversations
                .iter()
                .find(|c| c.link.ends_with(thread));
            row.cloned()
        };
        let link = of(&before).expect("listed").link;
        press(&nimbra, cx, Press::Done, &link);
        let content = told(&nimbra, cx, Kind::Inbox);
        assert!(of(&content).is_none(), "gone at once");
        let pressed = content.pressed.expect("to undo");
        assert_eq!(
            (pressed.said.as_str(), pressed.link),
            (&*t!("reading-done"), link)
        );
        assert!(in_inbox(fake, thread), "nothing is done yet");
        wait(cx);
        assert!(!in_inbox(fake, thread), "{thread}");
        assert!(of(&told(&nimbra, cx, Kind::Inbox)).is_none());
    }
    let after = told(&nimbra, cx, Kind::Unread).count;
    assert_eq!(
        after.parse::<u32>().unwrap() + 2,
        count.parse::<u32>().unwrap()
    );
}

#[test]
fn the_counts_go_down_as_a_button_is_pressed_and_undo_brings_all_back() {
    let mut app = gpui::TestAppContext::single();
    let servers = two_accounts();
    let (_one, ids, nimbra, cx) = launched_with(&mut app, &servers);
    counted(&nimbra, cx, &ids);
    let before = told(&nimbra, cx, Kind::Inbox);
    let count = told(&nimbra, cx, Kind::Unread).count;
    let link = before.list.conversations[0].link.clone();
    press(&nimbra, cx, Press::Done, &link);
    assert_ne!(told(&nimbra, cx, Kind::Unread).count, count);
    press(&nimbra, cx, Press::Undo, &link);
    assert_eq!(told(&nimbra, cx, Kind::Unread).count, count);
    assert_eq!(told(&nimbra, cx, Kind::Inbox), before);
    wait(cx);
    assert!(in_inbox(&servers[1], "h1"));
}

#[test]
fn reply_in_the_widget_opens_the_conversation_with_a_reply_begun() {
    for (row, thread) in [(0, "h1"), (1, "w1")] {
        let mut app = gpui::TestAppContext::single();
        let (_one, _, nimbra, cx) = launched_with(&mut app, &two_accounts());
        let rows = told(&nimbra, cx, Kind::Inbox).list.conversations;
        assert!(nimbra.update(cx, |n, cx| n.open_inbox_link(&rows[row].reply, cx)));
        cx.executor().advance_clock(Duration::from_secs(2));
        cx.run_until_parked();
        assert_eq!(open_thread(&nimbra, cx).as_deref(), Some(thread));
        let answers = |n: &Nimbra| {
            let composer = n.compose.as_ref()?;
            composer.answered.as_ref()?.thread.clone()
        };
        let answered = nimbra.read_with(cx, |n, _| answers(n));
        assert_eq!(answered.as_deref(), Some(thread));
        // The mail beside the reply being written is not opened over it.
        let other = &rows[1 - row].reply;
        assert!(nimbra.update(cx, |n, cx| n.open_inbox_link(other, cx)));
        cx.run_until_parked();
        let still = nimbra.read_with(cx, |n, _| answers(n));
        assert_eq!(still.as_deref(), Some(thread));
        assert!(nimbra.read_with(cx, |n, _| n.reply_when_open.is_none()));
    }
}

#[test]
fn a_button_does_nothing_to_a_conversation_the_widget_was_not_told() {
    let mut app = gpui::TestAppContext::single();
    let servers = two_accounts();
    let (_one, ids, nimbra, cx) = launched_with(&mut app, &servers);
    let link = format!("nimbra://inbox/{}?thread=w1", ids[0]);
    press(&nimbra, cx, Press::Done, &link);
    told(&nimbra, cx, Kind::Inbox);
    let elsewhere = format!("nimbra://inbox/{}?thread=w1", ids[1]);
    for link in [elsewhere.as_str(), "nimbra://inbox", "https://example.com"] {
        press(&nimbra, cx, Press::Done, link);
    }
    wait(cx);
    assert!(in_inbox(&servers[0], "w1"));
}

#[test]
fn a_button_still_held_is_carried_out_as_nimbra_quits() {
    let mut app = gpui::TestAppContext::single();
    let servers = two_accounts();
    let (_one, _, nimbra, cx) = launched_with(&mut app, &servers);
    let link = told(&nimbra, cx, Kind::Inbox).list.conversations[0]
        .link
        .clone();
    press(&nimbra, cx, Press::Done, &link);
    nimbra.update(cx, |n, cx| n.carry_out_presses(cx));
    cx.run_until_parked();
    assert!(!in_inbox(&servers[1], "h1"));
}

#[test]
fn undo_going_by_itself_has_nothing_drawn_again() {
    let mut app = gpui::TestAppContext::single();
    let (_one, ids, nimbra, cx) = launched_with(&mut app, &two_accounts());
    counted(&nimbra, cx, &ids);
    let link = told(&nimbra, cx, Kind::Inbox).list.conversations[0]
        .link
        .clone();
    press(&nimbra, cx, Press::Done, &link);
    let pressed = told(&nimbra, cx, Kind::Inbox);
    assert!(pressed.pressed.is_some());
    wait(cx);
    // What the widget was told last is still the answer to the press.
    assert_eq!(drawn(&nimbra, cx, Kind::Inbox), pressed);
}

#[test]
fn another_button_has_the_one_before_done_at_once_and_undo_is_for_the_last() {
    let mut app = gpui::TestAppContext::single();
    let servers = two_accounts();
    let (_one, _, nimbra, cx) = launched_with(&mut app, &servers);
    let rows = told(&nimbra, cx, Kind::Inbox).list.conversations;
    let [home, work] = [&rows[0].link, &rows[1].link];
    press(&nimbra, cx, Press::Done, home);
    press(&nimbra, cx, Press::Done, work);
    assert!(!in_inbox(&servers[1], "h1"), "without waiting");
    // Too late for the first, and in time for the second.
    press(&nimbra, cx, Press::Undo, home);
    press(&nimbra, cx, Press::Undo, work);
    let left = told(&nimbra, cx, Kind::Inbox);
    assert!(left.pressed.is_none());
    wait(cx);
    assert!(!in_inbox(&servers[1], "h1"));
    assert!(in_inbox(&servers[0], "w1"));
}

#[test]
fn accounts_have_names_short_enough_for_a_small_widget() {
    let names = |emails: &[&str]| {
        let accounts: Vec<(&str, &str)> = emails.iter().map(|email| (*email, *email)).collect();
        let names = super::widget_content::short_names(&accounts);
        let joined = names.into_iter().map(|(name, l)| format!("{l} {name}"));
        joined.collect::<Vec<_>>()
    };
    assert_eq!(
        names(&[
            "ana@gmail.com",
            "ana@icloud.com",
            "ana@northwind.co.uk",
            "press@northwind.co.uk"
        ]),
        [
            "G Gmail",
            "I iCloud",
            "A ana@northwind",
            "P press@northwind"
        ]
    );
    assert_eq!(
        names(&["ana@gmail.com", "alex@gmail.com"]),
        ["A ana@gmail", "A alex@gmail"]
    );
    assert_eq!(
        names(&["ana@one.example", "ana@mail.one.example"]),
        ["A ana@one.example", "A ana@mail.one.example"]
    );
    // The user's own name for one.
    let named = super::widget_content::short_names(&[("Work", "ana@gmail.com")]);
    assert_eq!(named, [("Work".to_string(), "W".to_string())]);
}

#[test]
fn a_large_inbox_widget_has_each_conversation_under_its_account() {
    let mut app = gpui::TestAppContext::single();
    let names = ["a", "b", "c", "d"];
    let servers = names.map(|name| {
        let fake = server_with(&format!("me@{name}.example"), &format!("{name}0"));
        let now = chrono::Utc::now().timestamp_millis();
        let nth = names.iter().position(|other| *other == name).unwrap() as i64;
        for i in 1..=4 {
            let at = now - nth * 1_000 - i * 60_000;
            fake.add(Fake::thread(
                &format!("{name}{i}"),
                &["INBOX", "UNREAD"],
                at,
            ));
        }
        fake
    });
    let (_one, ids, nimbra, cx) = launched_with(&mut app, &servers);
    counted(&nimbra, cx, &ids);
    let list = told(&nimbra, cx, Kind::Inbox).list;
    let newest = list.conversations.iter();
    let newest: Vec<_> = newest
        .map(|row| row.account.as_ref().expect("several").short.as_str())
        .collect();
    assert_eq!(
        newest,
        ["A", "B", "C", "D", "A", "B"],
        "together, each names its account"
    );
    let rows = |rows: &[&str]| rows.iter().map(|row| row.to_string()).collect::<Vec<_>>();
    // The newest account first, and the one there is no room for only counted.
    assert_eq!(
        grouped(&list),
        [
            ("A".to_string(), rows(&["a1", "a2"])),
            ("B".to_string(), rows(&["b1", "b2"])),
            ("C".to_string(), rows(&["c1"])),
        ]
    );
    let rest: Vec<_> = list.rest.iter().map(|a| a.short.as_str()).collect();
    assert_eq!(rest, ["D"]);
    // The account's next one takes the place of one that is done.
    let link = list.groups[1].conversations[1].link.clone();
    press(&nimbra, cx, Press::Done, &link);
    let pressed = told(&nimbra, cx, Kind::Inbox).list;
    assert_eq!(grouped(&pressed)[1], ("B".to_string(), rows(&["b1", "b3"])));
    wait(cx);
    assert!(!in_inbox(&servers[1], "b2"));
}

#[test]
fn an_account_with_little_mail_leaves_its_room_to_the_others() {
    let mut app = gpui::TestAppContext::single();
    let servers = two_accounts();
    let now = chrono::Utc::now().timestamp_millis();
    for i in 2..9 {
        servers[0].add(Fake::thread(&format!("w{i}"), &["INBOX"], now - i * 1_000));
    }
    let (_one, _, nimbra, cx) = launched_with(&mut app, &servers);
    let list = told(&nimbra, cx, Kind::Inbox).list;
    let sizes: Vec<_> = grouped(&list).iter().map(|(_, rows)| rows.len()).collect();
    assert_eq!(sizes, [5, 1]);
    assert!(list.rest.is_empty());
}

#[test]
fn a_single_account_is_not_named_in_the_inbox_widget() {
    let mut app = gpui::TestAppContext::single();
    let fake = server_with("me@work.example", "w0");
    let now = chrono::Utc::now().timestamp_millis();
    fake.add(Fake::thread("w1", &["INBOX"], now));
    let (_one, _, nimbra, cx) = launched_with(&mut app, &[fake]);
    let list = told(&nimbra, cx, Kind::Inbox).list;
    assert!(list.groups.is_empty() && !list.conversations.is_empty());
    assert!(list.conversations.iter().all(|row| row.account.is_none()));
}

#[test]
fn an_account_keeps_its_place_as_its_mail_is_done_until_new_mail_comes() {
    let mut app = gpui::TestAppContext::single();
    let servers = two_accounts();
    let now = chrono::Utc::now().timestamp_millis();
    servers[1].add(Fake::thread("h2", &["INBOX"], now - 90_000));
    let (_one, _, nimbra, cx) = launched_with(&mut app, &servers);
    let order = |content: &Content| -> Vec<String> {
        grouped(&content.list)
            .into_iter()
            .map(|(name, _)| name)
            .collect()
    };
    let before = told(&nimbra, cx, Kind::Inbox);
    assert_eq!(order(&before), ["Home", "Work"]);
    // The newest of all is done: Work now has the newest one left.
    press(
        &nimbra,
        cx,
        Press::Done,
        &before.list.groups[0].conversations[0].link,
    );
    assert_eq!(order(&told(&nimbra, cx, Kind::Inbox)), ["Home", "Work"]);
    wait(cx);
    assert_eq!(order(&told(&nimbra, cx, Kind::Inbox)), ["Home", "Work"]);
    // Mail that comes puts its account first.
    nimbra.update(cx, |n, _| {
        let work = n
            .widgets
            .rows
            .iter()
            .find(|m| m.id.as_deref() == Some("w1"));
        let mut new = work.expect("listed").clone();
        new.timestamp_ms = now + 60_000;
        n.widgets.listed(vec![new]);
    });
    assert_eq!(order(&told(&nimbra, cx, Kind::Inbox)), ["Work", "Home"]);
}
