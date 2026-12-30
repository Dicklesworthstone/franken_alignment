use super::*;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::Duration;

struct Folder(PathBuf);
impl Folder {
    fn new() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let path = std::env::temp_dir().join(format!(
            "fa-living-file-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&path).unwrap();
        Self(path)
    }
    fn file(&self) -> PathBuf {
        self.0.join("file")
    }
    /// A new file under the same name, as a producer should do it.
    fn replace(&self, bytes: &[u8]) {
        fs::write(self.0.join("next"), bytes).unwrap();
        fs::rename(self.0.join("next"), self.file()).unwrap();
    }
}
impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn a_file_replaced_during_the_reading_is_read_anew_and_the_old_bytes_are_gone() {
    let folder = Folder::new();
    folder.replace(b"old");
    let mut attempts = 0;
    let reading = read_with(&folder.file(), 100, enough(100), |attempt| {
        attempts += 1;
        if attempt < 3 {
            folder.replace(format!("new {attempt}").as_bytes());
        }
    })
    .unwrap();
    assert_eq!((reading.bytes.as_slice(), attempts), (&b"new 2"[..], 4));
    // Nobody disturbs: one attempt is enough.
    let mut attempts = 0;
    let quiet = read_with(&folder.file(), 100, enough(100), |_| attempts += 1).unwrap();
    assert_eq!((quiet, attempts), (reading, 1));
}

#[test]
fn a_sign_of_life_during_the_reading_costs_an_attempt_and_not_the_evidence() {
    let folder = Folder::new();
    folder.replace(b"same");
    let long_ago = SystemTime::now() - Duration::from_secs(3600);
    let touch = |to| {
        File::options()
            .write(true)
            .open(folder.file())
            .unwrap()
            .set_modified(to)
            .unwrap();
    };
    touch(long_ago);
    assert!(read(&folder.file(), 100).unwrap().written <= long_ago + Duration::from_secs(1));
    let now = SystemTime::now();
    let reading = read_with(&folder.file(), 100, enough(100), |attempt| {
        if attempt == 0 {
            touch(now);
        }
    })
    .unwrap();
    assert_eq!(reading.bytes, b"same");
    assert!(reading.written > long_ago + Duration::from_secs(1800));
}

#[test]
fn a_file_that_never_keeps_still_is_no_evidence_and_the_attempts_end() {
    let folder = Folder::new();
    folder.replace(b"0");
    let mut attempts = 0;
    let result = read_with(&folder.file(), 100, enough(100), |attempt| {
        attempts += 1;
        folder.replace(attempt.to_string().as_bytes());
    });
    assert_eq!(result, Err(ReadingError::NeverStill));
    assert_eq!(attempts, ATTEMPTS);
}

#[test]
fn all_attempts_share_the_bytes_that_were_set_aside() {
    let folder = Folder::new();
    // Three times 33 bytes fit into what one reading may take, a fourth time does not.
    for (disturbed, allowed) in [(2, true), (3, false)] {
        folder.replace(&[b'a'; 33]);
        let mut read = 0;
        let result = read_with(&folder.file(), 100, 101, |attempt| {
            read += 33;
            if attempt < disturbed {
                folder.replace(&[b'b'; 33]);
            }
        });
        assert_eq!(result.is_ok(), allowed, "{result:?}");
        assert_eq!(read, 99);
    }
    // Without such a budget a file as long as its limit gets every attempt.
    folder.replace(&[b'd'; 48]);
    let result = read_with(&folder.file(), 48, enough(48), |attempt| {
        if attempt + 1 < ATTEMPTS {
            folder.replace(&[b'e'; 48]);
        }
    });
    assert_eq!(result.unwrap().bytes, [b'e'; 48]);
    // The greatest file is not cut short, one byte more is refused.
    folder.replace(&[b'c'; 100]);
    for read in [read, read_once_paid] {
        assert_eq!(read(&folder.file(), 100).unwrap().bytes, [b'c'; 100]);
        assert_eq!(read(&folder.file(), 99), Err(ReadingError::TooLong));
    }
}

#[test]
fn links_folders_and_missing_files_are_refused_also_when_they_come_later() {
    let folder = Folder::new();
    let path = folder.file();
    assert_eq!(
        read(&path, 100),
        Err(ReadingError::Io(io::ErrorKind::NotFound))
    );
    fs::create_dir(&path).unwrap();
    assert_eq!(read(&path, 100), Err(ReadingError::NotAFile));
    fs::remove_dir(&path).unwrap();
    fs::write(folder.0.join("other"), b"other").unwrap();
    std::os::unix::fs::symlink(folder.0.join("other"), &path).unwrap();
    assert_eq!(read(&path, 100), Err(ReadingError::NotAFile));
    fs::remove_file(&path).unwrap();
    folder.replace(b"file");
    assert!(read(&path, 100).is_ok());
    let result = read_with(&path, 100, enough(100), |_| {
        fs::remove_file(&path).unwrap();
        std::os::unix::fs::symlink(folder.0.join("other"), &path).unwrap();
    });
    assert_eq!(result, Err(ReadingError::NotAFile));
}

/// No planned disturbance: a real producer that writes all the time.
#[test]
fn a_busy_producer_neither_breaks_a_reading_nor_mixes_two_versions() {
    let folder = Folder::new();
    folder.replace(&[b'a'; 4096]);
    let done = AtomicBool::new(false);
    std::thread::scope(|scope| {
        scope.spawn(|| {
            let mut letters = (b'a'..=b'z').cycle();
            while !done.load(Ordering::Relaxed) {
                folder.replace(&[letters.next().unwrap(); 4096]);
                std::thread::sleep(Duration::from_millis(1));
            }
        });
        let mut wrong = Vec::new();
        for _ in 0..300 {
            match read(&folder.file(), 1 << 20) {
                Ok(reading)
                    if reading.bytes.len() == 4096
                        && reading.bytes.iter().all(|byte| *byte == reading.bytes[0]) => {}
                other => wrong.push(other),
            }
        }
        done.store(true, Ordering::Relaxed);
        assert!(wrong.is_empty(), "{:?}", wrong.first());
    });
}
