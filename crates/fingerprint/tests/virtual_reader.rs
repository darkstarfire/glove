//! The client against the real fprintd, with the virtual reader of libfprint, on a private
//! bus: tools/fingerprint-check/check.sh starts them and runs this.

use glove_fingerprint::{remove, status, Event, Reader, Retry, Session};
use std::io::Write;
use std::os::unix::net::UnixStream;
use std::time::{Duration, Instant};

fn reader(cmd: &str) {
    let path = std::env::var("GLOVE_FPRINT_SOCK").expect("run by tools/fingerprint-check/check.sh");
    let t = Instant::now();
    loop {
        match UnixStream::connect(&path) {
            Ok(mut s) => return s.write_all(cmd.as_bytes()).unwrap(),
            Err(_) if t.elapsed() < Duration::from_secs(5) => std::thread::sleep(Duration::from_millis(20)),
            Err(e) => panic!("{path}: {e}"),
        }
    }
}

fn next(s: &Session) -> Event {
    s.wait(Duration::from_secs(5)).expect("no answer in 5 s")
}

fn enroll(finger: &str, print: &str) {
    let s = Session::enroll(finger);
    let Event::Ready(n) = next(&s) else { panic!() };
    for k in 1..=n {
        reader(&format!("SCAN {print}"));
        // The last reading comes as the end, not as one more.
        assert_eq!(next(&s), if k == n { Event::Done } else { Event::Stage }, "{k} of {n}");
    }
}

/// The simpler virtual reader does not look for the finger among all.
fn one_at_a_time() -> bool {
    std::env::var("GLOVE_FPRINT_KIND").as_deref() != Ok("storage")
}

#[test]
#[ignore = "needs tools/fingerprint-check/check.sh"]
fn the_whole_way() {
    let (r, fingers) = status();
    assert!(matches!(r, Reader::Ready { .. }), "{r:?}");
    assert!(fingers.is_empty());
    // Nothing enrolled: the check says so.
    assert!(matches!(next(&Session::verify("")), Event::Failed(_)));

    enroll("right-index-finger", "one");
    enroll("left-thumb", "two");
    let mut f = status().1;
    f.sort();
    assert_eq!(f, ["left-thumb", "right-index-finger"]);

    // Bad readings and another finger do not end the check; an enrolled one does. The reader
    // that compares one finger at a time says which, and goes to the next one.
    let s = Session::verify("");
    assert_eq!(next(&s), Event::Ready(1));
    let finger = |s: &Session| if one_at_a_time() { Some(next(s)) } else { None };
    let first = finger(&s);
    reader("RETRY 3");
    assert!(matches!(next(&s), Event::Retry(_)));
    reader("SCAN other");
    assert_eq!(next(&s), Event::NoMatch);
    let print = match finger(&s) {
        Some(Event::Finger(f)) => {
            assert!(first.is_some_and(|x| matches!(x, Event::Finger(_))));
            if f == "left-thumb" { "two" } else { "one" }
        }
        _ => "two",
    };
    reader(&format!("SCAN {print}"));
    assert_eq!(next(&s), Event::Done);
    drop(s);

    // A bad reading in the enrollment does not advance; giving up adds nothing and frees it.
    let s = Session::enroll("left-index-finger");
    assert!(matches!(next(&s), Event::Ready(_)));
    reader("RETRY 0");
    assert_eq!(next(&s), Event::Retry(Retry::Again));
    reader("SCAN three");
    assert_eq!(next(&s), Event::Stage);
    drop(s);
    let s = Session::verify("");
    assert_eq!(next(&s), Event::Ready(1), "the reader was not freed");
    drop(s);
    assert_eq!(status().1.len(), 2);

    // Taking them out.
    remove("left-thumb").unwrap();
    assert_eq!(status().1, ["right-index-finger"]);

    // The reader goes away in the middle.
    let s = Session::verify("");
    assert_eq!(next(&s), Event::Ready(1));
    // Only one finger enrolled: every reader waits for that one.
    assert_eq!(next(&s), Event::Finger("right-index-finger".into()));
    reader("UNPLUG");
    let mut e = next(&s);
    if e == Event::NoMatch {
        e = next(&s);
    }
    assert!(matches!(e, Event::Failed(_)), "{e:?}");
}
