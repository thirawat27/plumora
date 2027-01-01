use std::time::{Duration, Instant};

use plumora_link::{Button, Drawn, Notice, Pixels, Reply, Sender, Weight};

use super::{Board, KEPT, KEPT_OF_ONE, PATIENCE, REST, Why, Word};
use crate::read::{Came, Stays};
use crate::ways::{Way, Ways};

const SECOND: Duration = Duration::from_secs(1);

fn came(title: &str) -> Came {
    let from = Sender { program: "mail".into(), name: "Mail".into() };
    let buttons = vec![Button { name: "read".into(), text: "Read".into() }];
    let notice = Notice { title: title.into(), from, buttons, opens: true, ..Notice::default() };
    Came { notice, owner: Some(":1.5".into()), stays: Stays::Usual, is_transient: false, is_resident: false }
}

fn urgent(title: &str) -> Came {
    let mut came = came(title);
    (came.notice.weight, came.stays) = (Weight::Urgent, Stays::UntilClosed);
    came
}

/// The titles of those on the screen, and of all.
fn titles(board: &Board) -> (Vec<String>, Vec<String>) {
    let titles = |all: Vec<Notice>| all.into_iter().map(|notice| notice.title).collect();
    (titles(board.popups()), titles(board.list()))
}

fn is(popups: &[&str], list: &[&str]) -> (Vec<String>, Vec<String>) {
    let own = |all: &[&str]| all.iter().map(ToString::to_string).collect();
    (own(popups), own(list))
}

/// Without the program that hears them.
fn words(board: &mut Board) -> Vec<Word> {
    board.take_words().into_iter().map(|(_, word)| word).collect()
}

#[test]
fn one_pops_up_goes_and_stays_in_the_list() {
    let (mut board, now) = (Board::default(), Instant::now());
    let number = board.come(came("one"), 0, now, 7);
    board.look(now);
    assert_eq!(titles(&board), is(&["one"], &["one"]));
    assert_eq!((board.due(), board.list()[0].time), (Some(now + 6 * SECOND), 7));
    board.look(now + 6 * SECOND);
    assert_eq!(titles(&board), is(&[], &["one"]));
    // Its program can still hear of it.
    assert_eq!(words(&mut board), []);
    board.choose(number, "read".into(), Some("abc".into())).unwrap();
    let chosen = Word::Chosen(number, "read".into());
    assert_eq!(words(&mut board), [Word::Token(number, "abc".into()), chosen, Word::Closed(number, Why::Person)]);
    assert_eq!(titles(&board), is(&[], &[]));
    assert!(board.choose(number, "read".into(), None).is_err());
}

#[test]
fn only_a_few_are_there_at_once_and_urgent_ones_come_first() {
    let (mut board, now) = (Board::default(), Instant::now());
    for title in ["1", "2", "3", "4"] {
        board.come(came(title), 0, now, 0);
    }
    board.look(now);
    board.come(urgent("now"), 0, now, 0);
    board.look(now);
    assert_eq!(titles(&board).0, ["1", "2", "3"]);
    board.close(board.popups()[1].number, Why::Person);
    board.look(now + SECOND);
    assert_eq!(titles(&board).0, ["1", "3", "now"]);
    board.look(now + 6 * SECOND);
    assert_eq!(titles(&board).0, ["now", "4"]);
    board.look(now + 100 * SECOND);
    assert_eq!(titles(&board).0, ["now"]);
}

#[test]
fn what_waits_too_long_is_only_kept() {
    let (mut board, now) = (Board::default(), Instant::now());
    for title in ["1", "2", "3"] {
        board.come(urgent(title), 0, now, 0);
    }
    board.look(now);
    board.come(came("late"), 0, now, 0);
    board.look(now);
    assert_eq!(board.due(), Some(now + PATIENCE));
    board.look(now + PATIENCE);
    board.close_all();
    board.bring_back();
    board.look(now + PATIENCE);
    assert_eq!(titles(&board), is(&[], &["1", "2", "3", "late"]));
}

#[test]
fn none_goes_while_somebody_looks() {
    let (mut board, now) = (Board::default(), Instant::now());
    board.come(came("one"), 0, now, 0);
    board.look(now);
    board.hold(true, now);
    board.look(now + 100 * SECOND);
    assert_eq!((titles(&board).0.len(), board.due()), (1, None));
    board.hold(false, now + 100 * SECOND);
    board.look(now + 100 * SECOND);
    assert_eq!(board.due(), Some(now + 100 * SECOND + REST));
    board.look(now + 100 * SECOND + REST);
    assert!(board.popups().is_empty());
}

#[test]
fn a_program_can_change_its_own() {
    let (mut board, now) = (Board::default(), Instant::now());
    let first = board.come(came("one"), 0, now, 0);
    board.come(came("two"), 0, now, 0);
    board.look(now);
    let turn = board.popups()[0].turn;
    assert_eq!(board.come(came("new"), first, now + SECOND, 0), first);
    assert_eq!(titles(&board).0, ["new", "two"]);
    assert_ne!(board.popups()[0].turn, turn);
    board.look(now + 6 * SECOND);
    assert_eq!(titles(&board).0, ["new"], "its time has begun again");
    board.look(now + 7 * SECOND);
    let mut far = came("new");
    (far.notice.done, far.notice.text) = (Some(50), "half".into());
    board.come(far, first, now + 8 * SECOND, 0);
    board.look(now + 8 * SECOND);
    assert_eq!(titles(&board), is(&[], &["two", "new"]), "how far it is does not pop up again");
    let mut other = came("new");
    other.notice.text = "something else".into();
    board.come(other, first, now + 9 * SECOND, 0);
    board.look(now + 9 * SECOND);
    assert_eq!(titles(&board).0, ["new"]);
    // One that nobody knows gets the number that its program wants.
    assert_eq!((board.come(came("far"), 9000, now, 0), words(&mut board).len()), (9000, 0));
}

#[test]
fn the_same_is_not_said_twice_at_once() {
    let (mut board, now) = (Board::default(), Instant::now());
    let first = board.come(came("one"), 0, now, 0);
    board.look(now);
    let second = board.come(came("one"), 0, now, 0);
    board.look(now);
    assert_eq!(titles(&board), is(&["one"], &["one"]));
    assert_ne!(first, second);
    assert_eq!(words(&mut board), [Word::Closed(first, Why::Other)]);
    board.look(now + 6 * SECOND);
    board.come(came("one"), 0, now + 7 * SECOND, 0);
    board.look(now + 7 * SECOND);
    assert_eq!(titles(&board), is(&["one"], &["one", "one"]));
}

#[test]
fn who_wants_to_be_left_alone_is() {
    let (mut board, now) = (Board::default(), Instant::now());
    board.come(came("before"), 0, now, 0);
    board.come(urgent("fire"), 0, now, 0);
    board.look(now);
    board.set_ways(Ways { hours: Some((22, 7)), ..Ways::default() });
    assert!(!board.is_quiet() || board.hour < 7);
    board.set_hour(23);
    assert_eq!(titles(&board), is(&["fire"], &["before", "fire"]));
    let mut short = came("short");
    short.is_transient = true;
    let number = board.come(short, 0, now, 0);
    board.come(came("later"), 0, now, 0);
    board.look(now);
    assert_eq!(titles(&board), is(&["fire"], &["before", "fire", "later"]));
    assert_eq!(words(&mut board), [Word::Closed(number, Why::Other)]);
    board.set_hour(8);
    board.come(came("day"), 0, now, 0);
    board.look(now);
    assert_eq!(titles(&board).0, ["fire", "day"]);
}

#[test]
fn nothing_private_is_seen_by_others() {
    let (mut board, now) = (Board::default(), Instant::now());
    for (while_shown, left) in [(true, 0), (false, 1)] {
        board.set_ways(Ways { while_shown, ..Ways::default() });
        board.set_shown(false);
        board.come(came("private"), 0, now, 0);
        board.look(now);
        assert_eq!(board.popups().len(), 1);
        board.set_shown(true);
        assert_eq!((board.popups().len(), board.list().len()), (left, 1));
        board.close_all();
    }
}

#[test]
fn each_program_has_its_way() {
    let (mut board, now) = (Board::default(), Instant::now());
    let mut show = |way, is_quiet| {
        board.set_ways(Ways { is_quiet, programs: vec![("mail".into(), way)], ..Ways::default() });
        board.close_all();
        board.come(came("one"), 0, now, 0);
        board.look(now);
        (board.popups().len(), board.list().len())
    };
    assert_eq!([show(Way::Usual, false), show(Way::Usual, true)], [(1, 1), (0, 1)]);
    assert_eq!([show(Way::Always, true), show(Way::List, false), show(Way::Nothing, false)], [(1, 1), (0, 1), (0, 0)]);
    assert_eq!(board.senders().len(), 1);
}

#[test]
fn a_program_that_says_how_long_hears_the_end() {
    let (mut board, now) = (Board::default(), Instant::now());
    let mut long = came("long");
    long.stays = Stays::For(10 * SECOND);
    let mut short = came("short");
    (short.stays, short.is_transient) = (Stays::For(SECOND), true);
    let (long, short) = (board.come(long, 0, now, 0), board.come(short, 0, now, 0));
    board.look(now);
    board.look(now + SECOND);
    assert_eq!(board.popups().len(), 2, "people need time to read");
    board.look(now + 6 * SECOND);
    assert_eq!((words(&mut board), titles(&board)), (vec![Word::Closed(short, Why::Time)], is(&["long"], &["long"])));
    board.look(now + 10 * SECOND);
    assert_eq!((words(&mut board), titles(&board)), (vec![Word::Closed(long, Why::Time)], is(&[], &["long"])));
    assert!(board.list()[0].buttons.is_empty() && board.choose(long, "read".into(), None).is_err());
}

#[test]
fn an_answer_reaches_its_program() {
    let (mut board, now) = (Board::default(), Instant::now());
    let mut chat = came("chat");
    (chat.notice.reply, chat.is_resident) = (Some(Reply::default()), true);
    let number = board.come(chat, 0, now, 0);
    board.look(now);
    assert!(board.reply(number, " \n".into()).is_err());
    board.reply(number, "yes".into()).unwrap();
    assert_eq!(words(&mut board), [Word::Replied(number, "yes".into())]);
    assert_eq!(titles(&board), is(&[], &["chat"]), "it is resident");
    let other = board.come(came("other"), 0, now, 0);
    assert!(board.reply(other, "yes".into()).is_err());
}

#[test]
fn what_was_closed_comes_back_without_its_program() {
    let (mut board, now) = (Board::default(), Instant::now());
    let first = board.come(came("one"), 0, now, 1);
    board.come(came("two"), 0, now, 2);
    board.look(now);
    board.close(first, Why::Person);
    assert_eq!(words(&mut board), [Word::Closed(first, Why::Person)]);
    board.bring_back();
    board.bring_back();
    assert_eq!(titles(&board), is(&["two"], &["one", "two"]));
    assert!(board.list()[0].buttons.is_empty());
    board.left(Some(":1.9"));
    assert!(board.list()[1].opens);
    board.left(Some(":1.5"));
    assert!(!board.list()[1].opens);
    board.close_all();
    assert_eq!((words(&mut board), titles(&board)), (Vec::new(), is(&[], &[])));
    board.bring_back();
    assert_eq!(board.list().len(), 2);
}

#[test]
fn a_flood_does_not_fill_the_memory() {
    let (mut board, now) = (Board::default(), Instant::now());
    let picture = Drawn { pixels: Some(Pixels { size: (1, 1), bytes: vec![1; 4] }), ..Drawn::default() };
    for number in 0..500 {
        let mut one = came(&number.to_string());
        one.notice.from.program = format!("program {}", number % 7);
        one.notice.picture = Some(picture.clone());
        board.come(one, 0, now, 0);
        board.look(now);
    }
    assert_eq!((board.popups().len(), board.list().len()), (3, KEPT));
    assert!(board.list().iter().filter(|notice| notice.picture.is_some()).count() < 25);
    for number in 0..500 {
        board.come(came(&number.to_string()), 0, now, 0);
    }
    let of_one = board.list().iter().filter(|notice| notice.from.program == "mail").count();
    assert_eq!((of_one, board.list().len()), (KEPT_OF_ONE, KEPT));
    board.look(now);
    board.look(now + PATIENCE);
    assert!(board.popups().is_empty());
}
