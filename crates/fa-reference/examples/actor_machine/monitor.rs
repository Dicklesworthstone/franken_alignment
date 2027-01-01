//! QEMU's control line: hold the machine, let it go on, keep its state and bring it back.
use fa_reference::strict_json::{self, Json, Limits};
use std::collections::BTreeSet;
use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::time::Duration;

/// Keeping the state of a large machine can take minutes.
const PATIENCE: Duration = Duration::from_secs(600);
const MAX_ANSWER: u64 = 8 * 1024 * 1024;

pub(super) struct Monitor {
    line: BufReader<UnixStream>,
    asked: u64,
}

impl Monitor {
    /// QEMU talks to one program at a time. Another one has to wait here.
    pub(super) fn connect(path: &Path) -> Result<Self, String> {
        let stream = UnixStream::connect(path)
            .map_err(|error| format!("no machine at {}: {error}", path.display()))?;
        stream
            .set_read_timeout(Some(PATIENCE))
            .map_err(|error| error.to_string())?;
        let mut monitor = Self {
            line: BufReader::new(stream),
            asked: 0,
        };
        if monitor.read()?.get("QMP").is_none() {
            return Err(format!("{} is not a control line of QEMU", path.display()));
        }
        monitor.ask("qmp_capabilities", "{}")?;
        Ok(monitor)
    }

    fn read(&mut self) -> Result<Json, String> {
        let mut answer = Vec::new();
        (&mut self.line)
            .take(MAX_ANSWER)
            .read_until(b'\n', &mut answer)
            .map_err(|error| format!("the machine does not answer: {error}"))?;
        if answer.last() != Some(&b'\n') {
            return Err("the machine ended, or its answer is too long".into());
        }
        let limits = Limits {
            max_bytes: answer.len(),
            max_depth: 64,
            max_items: 1 << 18,
            max_string_bytes: 1 << 16,
        };
        strict_json::parse(&answer, limits).map_err(|error| error.to_string())
    }

    fn ask(&mut self, what: &str, with: &str) -> Result<Json, String> {
        self.asked += 1;
        let line = format!(
            "{{\"execute\":\"{what}\",\"arguments\":{with},\"id\":{}}}\n",
            self.asked
        );
        self.line
            .get_mut()
            .write_all(line.as_bytes())
            .map_err(|error| format!("the machine does not listen: {error}"))?;
        loop {
            let Json::Object(mut answer) = self.read()? else {
                return Err("the machine gave an answer of an unknown kind".into());
            };
            // In between it reports events, which have no number.
            if answer.get("id").and_then(Json::as_u64) != Some(self.asked) {
                continue;
            }
            return answer.remove("return").ok_or_else(|| {
                let why = answer
                    .get("error")
                    .and_then(|error| error.get("desc"))
                    .and_then(Json::as_str);
                format!("{what}: {}", why.unwrap_or("refused without a reason"))
            });
        }
    }

    /// What QEMU would print for a person. `line` is always one of our own, without quotes.
    fn print(&mut self, line: &str) -> Result<String, String> {
        let with = format!("{{\"command-line\":\"{line}\"}}");
        match self.ask("human-monitor-command", &with)? {
            Json::String(text) => Ok(text.trim().to_owned()),
            _ => Err(format!("{line}: no text came back")),
        }
    }

    /// These say nothing if they worked.
    fn order(&mut self, line: &str) -> Result<(), String> {
        match self.print(line)? {
            text if text.is_empty() => Ok(()),
            text => Err(format!("{line}: {text}")),
        }
    }

    fn check_held(&mut self) -> Result<(), String> {
        let status = self.ask("query-status", "{}")?;
        match status.get("running").and_then(Json::as_bool) {
            Some(false) => Ok(()),
            _ => Err("the machine does not stand still".into()),
        }
    }

    pub(super) fn hold(&mut self) -> Result<(), String> {
        self.ask("stop", "{}")?;
        self.check_held()
    }

    pub(super) fn go_on(&mut self) -> Result<(), String> {
        self.ask("cont", "{}").map(drop)
    }

    /// The states that every disk of the machine can bring back.
    pub(super) fn states(&mut self) -> Result<BTreeSet<String>, String> {
        let Json::Array(devices) = self.ask("query-block", "{}")? else {
            return Err("the machine does not list its disks".into());
        };
        let mut common: Option<BTreeSet<String>> = None;
        for disk in devices.iter().filter_map(|device| device.get("inserted")) {
            if disk.get("ro").and_then(Json::as_bool) == Some(true) {
                continue;
            }
            let states = disk
                .get("image")
                .and_then(|image| image.get("snapshots"))
                .and_then(Json::as_array)
                .unwrap_or_default();
            let names = states
                .iter()
                .filter_map(|state| state.get("name").and_then(Json::as_str))
                .map(str::to_owned)
                .collect::<BTreeSet<_>>();
            common = Some(match common {
                None => names,
                Some(earlier) => earlier.intersection(&names).cloned().collect(),
            });
        }
        common.ok_or_else(|| "the machine has no disk that can keep its state".into())
    }

    /// Keep the state of the held machine.
    pub(super) fn save(&mut self, name: &str) -> Result<(), String> {
        self.order(&format!("savevm {name}"))?;
        if self.states()?.contains(name) {
            Ok(())
        } else {
            Err(format!("the machine did not keep {name}"))
        }
    }

    pub(super) fn load(&mut self, name: &str) -> Result<(), String> {
        self.order(&format!("loadvm {name}"))?;
        self.check_held()
    }

    pub(super) fn forget(&mut self, name: &str) -> Result<(), String> {
        self.order(&format!("delvm {name}"))
    }

    /// Empty if it has none.
    pub(super) fn network(&mut self) -> Result<String, String> {
        self.print("info network")
    }
}
