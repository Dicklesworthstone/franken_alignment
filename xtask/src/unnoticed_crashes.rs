//! A test can pass because something crashed.
//!
//! Many tests start other programs, such as a synthetic judge. A test that expects such a
//! judge to refuse is content with one that has crashed. That happened: for weeks, every
//! complete run passed although two judges crashed in it. A test that passes keeps its own
//! panics to itself, and a test that looks at another program reads what it says. So a
//! panic that reaches the output of a passing run is one that no test has looked at.

use std::io::{self, BufRead, BufReader, Read, Write};

/// Pass on, byte for byte, what a command says, and return the lines that report a panic.
pub fn pass_on(from: impl Read, mut to: impl Write) -> io::Result<Vec<String>> {
    let mut from = BufReader::new(from);
    let (mut line, mut panics) = (Vec::new(), Vec::new());
    while from.read_until(b'\n', &mut line)? > 0 {
        to.write_all(&line)?;
        let text = String::from_utf8_lossy(&line);
        if let Some(start) = text.find("thread '")
            && text[start..].contains(" panicked at ")
        {
            panics.push(text[start..].trim_end().to_owned());
        }
        line.clear();
    }
    Ok(panics)
}

/// For a command that has succeeded. Only tests are held to this.
pub fn refuse(arguments: &[&str], panics: &[String]) -> Result<(), String> {
    if arguments.first() != Some(&"test") || panics.is_empty() {
        return Ok(());
    }
    Err(format!(
        "every test passed, but {} panics were seen that no test has looked at. What was started there has crashed, and its test may have passed for that reason alone:\n{}",
        panics.len(),
        panics.join("\n")
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// From the log of the complete run that passed on 2027-01-01.
    const CRASHED: &str = "\nthread 'tests::synthetic_helper_process' (3638833) panicked at crates/fa-reference/examples/supervise_publication/tests.rs:166:13:\nassertion failed: input.actual_input().submitted_bytes()\n";

    fn seen(bytes: &[u8]) -> (Vec<u8>, Vec<String>) {
        let mut shown = Vec::new();
        let panics = pass_on(bytes, &mut shown).unwrap();
        (shown, panics)
    }

    #[test]
    fn a_crash_that_no_test_looked_at_is_named_and_refuses_a_passing_run() {
        let (shown, panics) = seen(CRASHED.as_bytes());
        assert_eq!(shown, CRASHED.as_bytes());
        assert_eq!(panics.len(), 1, "{panics:?}");
        let error = refuse(&["test", "--workspace"], &panics).unwrap_err();
        assert!(error.contains("tests::synthetic_helper_process"), "{error}");
        // Two programs may write into one line, and the last line may have no end.
        let (_, panics) = seen(b"running 1 testthread '<unnamed>' (7) panicked at a.rs:1:2:");
        assert_eq!(panics, ["thread '<unnamed>' (7) panicked at a.rs:1:2:"]);
    }

    #[test]
    fn a_test_about_a_panic_is_no_crash_and_a_build_is_not_held_to_this() {
        let quiet = "test a_judge_that_panicked_is_a_hold ... ok\nReviewer thread ended\n";
        assert_eq!(seen(quiet.as_bytes()), (quiet.into(), Vec::new()));
        assert_eq!(refuse(&["test"], &[]), Ok(()));
        let (_, panics) = seen(CRASHED.as_bytes());
        assert_eq!(refuse(&["clippy", "--workspace"], &panics), Ok(()));
    }

    #[test]
    fn everything_is_passed_on_unchanged_even_if_it_is_no_text() {
        let bytes = [b"\xff\xfe thread\r\n".as_slice(), b"\n\n", b"no end \xf0"].concat();
        assert_eq!(seen(&bytes), (bytes.clone(), Vec::new()));
    }

    #[test]
    fn output_that_cannot_be_passed_on_is_an_error() {
        struct Full;
        impl Write for Full {
            fn write(&mut self, _: &[u8]) -> io::Result<usize> {
                Err(io::ErrorKind::StorageFull.into())
            }
            fn flush(&mut self) -> io::Result<()> {
                Ok(())
            }
        }
        assert!(pass_on(CRASHED.as_bytes(), Full).is_err());
    }
}
