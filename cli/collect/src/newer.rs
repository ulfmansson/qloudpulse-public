//! Saying that a newer release is out from a process that stays up (`ui`, `run`): once at the start, and again when
//! a day's check finds another one. The commands that finish say it after their output instead (`main`).

use std::time::Duration;

/// Says whether a newer release is out: the line to show, or nothing. It asks GitHub at most once a day itself.
pub type Check = fn() -> Option<String>;

const EVERY: Duration = Duration::from_secs(24 * 60 * 60);

/// Runs `check` beside the caller, now and then every day for as long as the process lives. `say` gets a line when
/// it differs from the last one said, so a loop left running for a week does not repeat itself daily.
pub fn watch(check: Check, say: impl Fn(&str) + Send + 'static) {
    std::thread::spawn(move || {
        let mut said = None;
        loop {
            say_if_new(check(), &mut said, &say);
            std::thread::sleep(EVERY);
        }
    });
}

/// On stderr, as every line of the client that is not a log line.
pub fn on_stderr(line: &str) {
    eprintln!("qloudpulse-collect: {line}");
}

fn say_if_new(found: Option<String>, said: &mut Option<String>, say: impl Fn(&str)) {
    if let Some(line) = found
        && said.as_ref() != Some(&line)
    {
        say(&line);
        *said = Some(line);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    #[test]
    fn a_release_is_said_once_and_the_next_one_again() {
        let heard = RefCell::new(vec![]);
        let mut said = None;
        for found in [None, Some("0.5.0"), Some("0.5.0"), None, Some("0.5.0"), Some("0.5.1")] {
            say_if_new(found.map(str::to_string), &mut said, |l| {
                heard.borrow_mut().push(l.to_string())
            });
        }
        assert_eq!(*heard.borrow(), ["0.5.0", "0.5.1"]);
    }
}
