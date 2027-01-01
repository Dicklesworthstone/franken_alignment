//! Measures every case of a test in a process of its own, so that no case profits from the memory
//! of another one. What is measured is printed as JSON, one object in a line.
#![allow(dead_code)]
use std::hint::black_box;
use std::process::Command;
use std::time::{Duration, Instant};

/// Names the case for the process that measures it.
const CASE: &str = "FA_CASE";

/// The most memory that this process has used so far, in KiB. Only Linux says so.
pub fn peak_kib() -> Option<u64> {
    let status = std::fs::read_to_string("/proc/self/status").ok()?;
    let line = status.lines().find(|line| line.starts_with("VmHWM:"))?;
    line.split_whitespace().nth(1)?.parse().ok()
}

/// From now on the peak is what comes next. Returns what is in use.
pub fn forget_the_peak() -> Option<u64> {
    std::fs::write("/proc/self/clear_refs", "5").ok()?;
    peak_kib()
}

/// What something costs. The first time it is cold: nothing of it has been done in this process.
pub struct Cost {
    pub first: Duration,
    pub median: Duration,
    pub longest: Duration,
    /// How much more memory the first time needed at its peak. The parts of the program that it
    /// used for the first time are in this number too.
    pub peak_kib: Option<u64>,
}

impl Cost {
    /// Does it once, and then `times` times more. Returns what the first time gave.
    pub fn of<T>(times: usize, mut work: impl FnMut() -> T) -> (T, Self) {
        let mut later = Vec::with_capacity(times);
        let before = forget_the_peak();
        let begun = Instant::now();
        let given = black_box(work());
        let first = begun.elapsed();
        let peak = peak_kib().zip(before);
        for _ in 0..times {
            let begun = Instant::now();
            let again = black_box(work());
            later.push(begun.elapsed());
            drop(again);
        }
        later.sort_unstable();
        let cost = Self {
            first,
            median: later[times / 2],
            longest: later[times - 1],
            peak_kib: peak.map(|(peak, before)| peak.saturating_sub(before)),
        };
        (given, cost)
    }

    /// The fields of a JSON object, without its braces.
    pub fn json(&self) -> String {
        format!(
            "\"optimized\":{},\"first_us\":{},\"median_us\":{},\"longest_us\":{},\"peak_kib\":{}",
            !cfg!(debug_assertions),
            self.first.as_micros(),
            self.median.as_micros(),
            self.longest.as_micros(),
            self.peak_kib
                .map_or("null".to_owned(), |kib| kib.to_string()),
        )
    }
}

/// Called by the test with this name, which starts itself once for every case.
pub fn for_each_case(test: &str, cases: usize, measure: impl FnOnce(usize)) {
    if let Ok(case) = std::env::var(CASE) {
        return measure(case.parse().unwrap());
    }
    for case in 0..cases {
        let output = Command::new(std::env::current_exe().unwrap())
            .args(["--exact", test, "--nocapture"])
            .env(CASE, case.to_string())
            .output()
            .unwrap();
        let said = String::from_utf8_lossy(&output.stdout);
        let errors = String::from_utf8_lossy(&output.stderr);
        assert!(output.status.success(), "case {case}: {said}{errors}");
        let told: Vec<_> = said
            .lines()
            .filter_map(|line| line.find("{\"schema\"").map(|start| &line[start..]))
            .collect();
        assert!(!told.is_empty(), "case {case} measured nothing: {said}");
        println!("{}", told.join("\n"));
    }
}
