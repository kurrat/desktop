//! The sample mail with its Spaces (`NIMBRA_DEMO=1 NIMBRA_SPACES=1`): each account's own
//! inbox, the invitation sent to two of them, mail arriving on its schedule or from the
//! palette, and its notifications decided as a real account's are (a muted Space silent).

use super::app_tests::{OneApp, open, wait};
use super::palette::PaletteRun;
use super::sample_spaces::TOLD;
use super::spaces_tests::{clear_every_row, space_counts, switch, unread_of, zero_or_rows};
use super::*;
use crate::data::sample_accounts::{self, GMAIL, HELLO, ICLOUD, PRESS, WORK};

/// The sample with its Spaces on a fresh window, on Work's All inboxes. Its Spaces' ids by
/// name.
fn sample(
    app: &mut gpui::TestAppContext,
) -> (
    OneApp,
    Entity<Nimbra>,
    &mut gpui::VisualTestContext,
    HashMap<String, String>,
) {
    let (one, nimbra, cx) = open(app);
    let ids = nimbra.update(cx, |n, cx| {
        assert!(n.is_demo());
        n.use_sample_spaces();
        cx.notify();
        n.settings
            .spaces
            .iter()
            .map(|s| (s.name.clone(), s.id.clone()))
            .collect()
    });
    cx.run_until_parked();
    TOLD.with(|told| told.borrow_mut().clear());
    (one, nimbra, cx, ids)
}

/// What the list shows: each row's account and subject, in order.
fn listed(nimbra: &Entity<Nimbra>, cx: &mut gpui::VisualTestContext) -> Vec<(String, String)> {
    nimbra.read_with(cx, |n, _| {
        n.visible()
            .into_iter()
            .map(|i| {
                let m = &n.mails[i];
                (n.account_of(m).to_string(), m.subject.clone())
            })
            .collect()
    })
}

/// The sample's own rows of an account, by subject.
fn own(account: &str) -> Vec<String> {
    sample_accounts::inboxes()
        .into_iter()
        .filter(|m| m.account.as_deref() == Some(account))
        .map(|m| m.subject.clone())
        .collect()
}

fn show_account(nimbra: &Entity<Nimbra>, cx: &mut gpui::VisualTestContext, id: &str) {
    nimbra.update(cx, |n, cx| n.switch_account(id.to_string(), cx));
    cx.run_until_parked();
}

fn deliver(nimbra: &Entity<Nimbra>, cx: &mut gpui::VisualTestContext, times: usize) {
    for _ in 0..times {
        assert!(nimbra.update(cx, |n, cx| n.deliver_sample_mail(cx)));
    }
    cx.run_until_parked();
}

/// The notifications shown since the last look, sorted.
fn told() -> Vec<String> {
    let mut told = TOLD.with(|told| std::mem::take(&mut *told.borrow_mut()));
    told.sort();
    told
}

const INVITE: &str = "You're invited: Config Europe 2027, Amsterdam";

#[test]
fn each_sample_account_lists_only_its_own_rows() {
    let mut app = gpui::TestAppContext::single();
    let (_one, nimbra, cx, ids) = sample(&mut app);
    // Work's All inboxes: both its accounts' rows, nobody else's.
    nimbra.read_with(cx, |n, _| assert_eq!(n.mailbox, View::ALL_INBOXES));
    let all = listed(&nimbra, cx);
    assert_eq!(all.len(), own(WORK).len() + own(HELLO).len());
    for account in [WORK, HELLO] {
        assert!(all.iter().any(|(a, _)| a == account), "{account}");
    }
    // Each account on its own: its rows, in their order.
    for account in [WORK, HELLO] {
        show_account(&nimbra, cx, account);
        nimbra.read_with(cx, |n, _| {
            assert_eq!(n.mailbox, View::Inbox);
            assert_eq!(n.account_id, account);
        });
        let rows = listed(&nimbra, cx);
        assert!(rows.iter().all(|(a, _)| a == account), "{rows:?}");
        let subjects: Vec<String> = rows.into_iter().map(|(_, s)| s).collect();
        assert_eq!(subjects, own(account));
    }
    // Personal's: its two accounts', and nothing of Work's but the invitation both got.
    switch(&nimbra, cx, &ids["Personal"]);
    nimbra.read_with(cx, |n, _| assert_eq!(n.mailbox, View::ALL_INBOXES));
    let personal = listed(&nimbra, cx);
    assert_eq!(personal.len(), own(GMAIL).len() + own(ICLOUD).len());
    assert!(personal.iter().all(|(a, _)| a == GMAIL || a == ICLOUD));
    let work: Vec<String> = all.into_iter().map(|(_, s)| s).collect();
    let both: Vec<&String> = personal
        .iter()
        .map(|(_, s)| s)
        .filter(|s| work.contains(s))
        .collect();
    assert_eq!(both, [INVITE]);
    // Side project, one account: its Inbox.
    switch(&nimbra, cx, &ids["Side project"]);
    nimbra.read_with(cx, |n, _| {
        assert_eq!(n.mailbox, View::Inbox);
        assert_eq!(n.account_id, PRESS);
    });
    let subjects: Vec<String> = listed(&nimbra, cx).into_iter().map(|(_, s)| s).collect();
    assert_eq!(subjects, own(PRESS));
}

#[test]
fn the_invitation_to_two_accounts_is_a_row_of_each_and_archiving_one_leaves_the_other() {
    let mut app = gpui::TestAppContext::single();
    let (_one, nimbra, cx, ids) = sample(&mut app);
    show_account(&nimbra, cx, WORK);
    let before = nimbra.read_with(cx, |n, _| {
        (n.inbox_unread_of(WORK), n.inbox_unread_of(GMAIL))
    });
    // Done on Work's copy.
    nimbra.update(cx, |n, cx| {
        let row = n
            .visible()
            .into_iter()
            .find(|&i| n.mails[i].subject == INVITE)
            .expect("the invitation in Work");
        assert!(n.mails[row].unread);
        n.picked.clear();
        n.selected = row;
        n.mark_done(cx);
    });
    cx.run_until_parked();
    assert!(!listed(&nimbra, cx).iter().any(|(_, s)| s == INVITE));
    nimbra.read_with(cx, |n, _| {
        assert_eq!(n.inbox_unread_of(WORK), before.0 - 1);
        assert_eq!(n.inbox_unread_of(GMAIL), before.1);
    });
    // The Gmail account's is still there, unread.
    switch(&nimbra, cx, &ids["Personal"]);
    show_account(&nimbra, cx, GMAIL);
    nimbra.read_with(cx, |n, _| {
        let row = n
            .visible()
            .into_iter()
            .find(|&i| n.mails[i].subject == INVITE)
            .expect("the invitation still in Personal");
        assert!(n.mails[row].unread);
    });
}

#[test]
fn the_samples_all_inboxes_cleared_is_inbox_zero() {
    let mut app = gpui::TestAppContext::single();
    let (_one, nimbra, cx, _) = sample(&mut app);
    assert!(!zero_or_rows(&nimbra, cx).1.is_empty());
    clear_every_row(&nimbra, cx);
    assert_eq!(zero_or_rows(&nimbra, cx), (true, vec![]));
}

#[test]
fn each_sample_space_keeps_its_own_rows_and_place() {
    let mut app = gpui::TestAppContext::single();
    let (_one, nimbra, cx, ids) = sample(&mut app);
    let (work, personal, side) = (&ids["Work"], &ids["Personal"], &ids["Side project"]);
    clear_every_row(&nimbra, cx);
    // Personal (two accounts): its own All inboxes, every row still there.
    switch(&nimbra, cx, personal);
    nimbra.read_with(cx, |n, _| assert_eq!(n.mailbox, View::ALL_INBOXES));
    assert_eq!(
        listed(&nimbra, cx).len(),
        own(GMAIL).len() + own(ICLOUD).len()
    );
    // Left on its iCloud account's Inbox.
    show_account(&nimbra, cx, ICLOUD);
    // Side project (one account): its Inbox, never an All inboxes it has not got.
    switch(&nimbra, cx, side);
    nimbra.read_with(cx, |n, _| assert_eq!(n.mailbox, View::Inbox));
    assert_eq!(listed(&nimbra, cx).len(), own(PRESS).len());
    // Work: still Inbox zero.
    switch(&nimbra, cx, work);
    nimbra.read_with(cx, |n, _| assert_eq!(n.mailbox, View::ALL_INBOXES));
    assert_eq!(zero_or_rows(&nimbra, cx), (true, vec![]));
    // Personal comes back where it was left.
    switch(&nimbra, cx, personal);
    nimbra.read_with(cx, |n, _| {
        assert_eq!(n.mailbox, View::Inbox);
        assert_eq!(n.account_id, ICLOUD);
    });
    let subjects: Vec<String> = listed(&nimbra, cx).into_iter().map(|(_, s)| s).collect();
    assert_eq!(subjects, own(ICLOUD));
}

#[test]
fn the_samples_counts_and_dots_are_each_accounts_own_and_follow_what_is_cleared() {
    let mut app = gpui::TestAppContext::single();
    let (_one, nimbra, cx, ids) = sample(&mut app);
    let (work, personal, side) = (&ids["Work"], &ids["Personal"], &ids["Side project"]);
    let unread = |account: &str| {
        let n = sample_accounts::inboxes()
            .iter()
            .filter(|m| m.account.as_deref() == Some(account) && m.unread)
            .count();
        u32::try_from(n).unwrap()
    };
    // Work's numbers: each account's own unread, summed under All inboxes.
    let (all, rows, every) = space_counts(&nimbra, cx);
    assert_eq!(rows, [unread(WORK), unread(HELLO)]);
    assert_eq!((all, every), (unread(WORK) + unread(HELLO), all));
    // The other Spaces' dots: theirs.
    assert_eq!(
        unread_of(&nimbra, cx, personal),
        unread(GMAIL) + unread(ICLOUD)
    );
    assert_eq!(unread_of(&nimbra, cx, side), unread(PRESS));
    clear_every_row(&nimbra, cx);
    assert_eq!(space_counts(&nimbra, cx), (0, vec![0, 0], 0));
    assert_eq!(
        unread_of(&nimbra, cx, personal),
        unread(GMAIL) + unread(ICLOUD)
    );
    // Personal cleared too: Work's dot stays out once it is not shown.
    switch(&nimbra, cx, personal);
    assert_eq!(unread_of(&nimbra, cx, work), 0);
    clear_every_row(&nimbra, cx);
    assert_eq!(space_counts(&nimbra, cx), (0, vec![0, 0], 0));
    assert_eq!(unread_of(&nimbra, cx, side), unread(PRESS));
}

#[test]
fn an_arrival_in_a_space_not_shown_lights_its_dot_and_raises_its_counts() {
    let mut app = gpui::TestAppContext::single();
    let (_one, nimbra, cx, ids) = sample(&mut app);
    let personal = &ids["Personal"];
    let all = space_counts(&nimbra, cx).0;
    let before = nimbra.read_with(cx, |n, _| {
        (
            n.inbox_unread_of(GMAIL),
            n.space_unread(personal),
            n.badge_count(),
            all,
        )
    });
    // The first two: to Work's account (shown), then to the Gmail one (Personal).
    deliver(&nimbra, cx, 2);
    nimbra.read_with(cx, |n, _| {
        assert_eq!(n.inbox_unread_of(GMAIL), before.0 + 1);
        assert_eq!(n.space_unread(personal), before.1 + 1);
        assert_eq!(n.badge_count(), before.2 + 2);
    });
    // Work's own on top of its All inboxes, unread and counted.
    assert_eq!(space_counts(&nimbra, cx).0, before.3 + 1);
    let top = listed(&nimbra, cx)[0].clone();
    assert_eq!(
        top,
        (WORK.to_string(), "Standup moved to 10:15".to_string())
    );
    // Personal's All inboxes has its own on top.
    switch(&nimbra, cx, personal);
    let top = listed(&nimbra, cx)[0].clone();
    assert_eq!(
        top,
        (GMAIL.to_string(), "Bring the photo album?".to_string())
    );
    assert!(
        listed(&nimbra, cx)
            .iter()
            .all(|(a, _)| a == GMAIL || a == ICLOUD)
    );
}

#[test]
fn a_muted_spaces_arrival_tells_nothing_while_the_same_mail_elsewhere_notifies() {
    let mut app = gpui::TestAppContext::single();
    let (_one, nimbra, cx, ids) = sample(&mut app);
    let side = ids["Side project"].clone();
    let before = nimbra.update(cx, |n, cx| {
        n.settings.notifications = true;
        n.toggle_space_muted(&side, cx);
        assert!(n.settings.muted_spaces.contains(&side));
        n.inbox_unread_of(PRESS)
    });
    let index = nimbra.read_with(cx, |n, _| n.mails.len());
    // Through the sixth: Work, Gmail, press (muted), hello, iCloud, then Work and press at
    // once.
    deliver(&nimbra, cx, 6);
    let id = |account: &str, n: usize| format!("acct:{account}:sample-{}", index + n);
    let mut expected = vec![
        id(WORK, 0),
        id(GMAIL, 1),
        id(HELLO, 3),
        id(ICLOUD, 4),
        id(WORK, 5),
    ];
    expected.sort();
    assert_eq!(told(), expected);
    // The muted Space's mail still came: counted, its dot quiet grey (muted means quiet,
    // not hidden), and left out of the Dock badge.
    nimbra.read_with(cx, |n, _| {
        assert_eq!(n.inbox_unread_of(PRESS), before + 2);
        assert!(n.space_unread(&side) >= before + 2);
        let t = Theme::of(true);
        let space = n.settings.spaces.iter().find(|s| s.id == side).unwrap();
        assert_eq!(n.space_dot(&t, space).map(|(c, _)| c), Some(t.text3));
        let unmuted: u32 = n
            .settings
            .on_accounts()
            .filter(|a| !super::system_events::off_badge(&n.settings, &a.id))
            .map(|a| n.sample_inbox_unread(&a.id))
            .sum();
        assert_eq!(n.badge_count(), unmuted);
    });
    // Unmuted, its next one is told about.
    nimbra.update(cx, |n, cx| n.toggle_space_muted(&side, cx));
    deliver(&nimbra, cx, 3);
    // (The sixth was two rows.)
    let mut next = vec![id(GMAIL, 7), id(HELLO, 8), id(PRESS, 9)];
    next.sort();
    assert_eq!(told(), next);
}

#[test]
fn a_click_on_an_arrivals_notification_opens_it_in_its_space() {
    let mut app = gpui::TestAppContext::single();
    let (_one, nimbra, cx, ids) = sample(&mut app);
    deliver(&nimbra, cx, 2);
    let notified = told()
        .into_iter()
        .find(|id| id.starts_with("acct::"))
        .unwrap();
    nimbra.update(cx, |n, cx| n.open_thread(notified, cx));
    cx.run_until_parked();
    nimbra.read_with(cx, |n, _| {
        assert_eq!(n.settings.active_space_id(), ids["Personal"]);
        let open = &n.mails[n.selected];
        assert_eq!(open.subject, "Bring the photo album?");
        assert_eq!(n.account_of(open), GMAIL);
    });
}

#[test]
fn deliver_sample_mail_in_the_palette_brings_the_next_one_at_once() {
    let mut app = gpui::TestAppContext::single();
    let (_one, nimbra, cx, _) = sample(&mut app);
    let before = nimbra.read_with(cx, |n, _| n.mails.len());
    cx.simulate_keystrokes("secondary-k");
    cx.simulate_input("deliver sample");
    cx.run_until_parked();
    let first = nimbra.read_with(cx, |n, _| n.palette_rows.first().map(|r| r.run.clone()));
    assert_eq!(first, Some(PaletteRun::DeliverSample));
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    nimbra.read_with(cx, |n, _| {
        assert_eq!(n.mails.len(), before + 1);
        assert_eq!(n.mails[before].subject, "Standup moved to 10:15");
    });
    assert_eq!(listed(&nimbra, cx)[0].1, "Standup moved to 10:15");
}

#[test]
fn the_schedule_brings_the_first_after_20_seconds_then_the_next() {
    let mut app = gpui::TestAppContext::single();
    let (_one, nimbra, cx, _) = sample(&mut app);
    let before = nimbra.read_with(cx, |n, _| n.mails.len());
    nimbra.update(cx, |n, cx| n.start_sample_arrivals(cx));
    wait(cx, Duration::from_secs(15));
    assert_eq!(nimbra.read_with(cx, |n, _| n.mails.len()), before);
    wait(cx, Duration::from_secs(6));
    assert_eq!(nimbra.read_with(cx, |n, _| n.mails.len()), before + 1);
    // The next waits its 55 seconds.
    wait(cx, Duration::from_secs(50));
    assert_eq!(nimbra.read_with(cx, |n, _| n.mails.len()), before + 1);
    wait(cx, Duration::from_secs(6));
    assert_eq!(nimbra.read_with(cx, |n, _| n.mails.len()), before + 2);
}

#[test]
fn without_its_spaces_the_sample_is_as_before_and_nothing_arrives() {
    let mut app = gpui::TestAppContext::single();
    let (_one, nimbra, cx) = open(&mut app);
    let subjects = |mails: &[Mail]| -> Vec<String> {
        mails
            .iter()
            .filter(|m| !m.labels.iter().any(|l| l == SCHEDULED_LABEL))
            .map(|m| m.subject.clone())
            .collect()
    };
    nimbra.update(cx, |n, cx| {
        assert!(n.is_demo() && !n.sample_spaces);
        assert_eq!(subjects(&n.mails), subjects(&crate::data::inbox()));
        assert!(n.mails.iter().all(|m| m.account.is_none()));
        n.start_sample_arrivals(cx);
        assert!(n.sample_arrivals.is_none());
        assert!(!n.deliver_sample_mail(cx));
    });
    // Not in the palette.
    cx.simulate_keystrokes("secondary-k");
    cx.simulate_input("deliver sample");
    cx.run_until_parked();
    nimbra.read_with(cx, |n, _| {
        assert!(n.palette);
        assert!(
            !n.palette_rows
                .iter()
                .any(|r| r.run == PaletteRun::DeliverSample)
        );
    });
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    let before = nimbra.read_with(cx, |n, _| n.mails.len());
    wait(cx, Duration::from_secs(300));
    assert_eq!(nimbra.read_with(cx, |n, _| n.mails.len()), before);
    assert!(told().is_empty());
}

#[cfg(target_os = "macos")]
#[test]
fn reply_in_the_widget_answers_each_mail_it_lists_whatever_its_space() {
    for row in 0..6 {
        let mut app = gpui::TestAppContext::single();
        let (_one, nimbra, cx, _) = sample(&mut app);
        deliver(&nimbra, cx, 8);
        let (answer, content) = std::sync::mpsc::sync_channel(1);
        nimbra.update(cx, |n, cx| {
            n.widget_asked(crate::widgets::Kind::Inbox, Some(answer), cx)
        });
        cx.run_until_parked();
        let list = content.try_recv().expect("the app answers").list;
        let asked = &list.conversations[row];
        nimbra.update(cx, |n, cx| n.open_inbox_link(&asked.reply, cx));
        cx.run_until_parked();
        nimbra.read_with(cx, |n, _| {
            let composer = n.compose.as_ref().expect("a reply is begun");
            assert!(composer.answered.is_some(), "{}", asked.reply);
            assert_eq!(n.mails[n.selected].subject, asked.subject);
        });
    }
}
