//! Complete bounded operator intake before ANY connection. A mistake in the fleet file
//! refuses the whole command. A mistake in the profile of one member only costs that
//! member: in an emergency the others are stopped all the same. A member profile is
//! the original independent peer profile, never the supervisor CONFIG or a
//! claimed audience learned from a socket offer.
use super::super::{MAX_PROFILE_BYTES, PeerProfile};
use crate::config::{debug, read_regular};
use fa_reference::strict_json::{self, Json, Limits};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Component, Path, PathBuf};
use std::time::Duration;

pub(super) const MAX_MEMBERS: usize = 64;
const MAX_MANIFEST_BYTES: usize = 128 * 1024;
const MAX_STEPS_PER_PEER: usize = 65_536;

#[derive(Clone, Debug)]
pub(super) struct Member {
    pub id: u64,
    pub operation: u64,
    pub peer: PeerProfile,
}
/// Why a member of the fleet file is not even tried.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Fault {
    /// Its profile is missing, unreadable or invalid.
    Profile,
    /// An earlier member already has this operation and exactly this profile.
    Duplicate,
}
impl Fault {
    pub fn label(self) -> &'static str {
        match self {
            Self::Profile => "profile",
            Self::Duplicate => "duplicate",
        }
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct LeftOut {
    pub id: u64,
    pub operation: u64,
    pub fault: Fault,
    pub detail: String,
}
#[derive(Clone, Debug)]
pub(super) struct Plan {
    pub runtime: Duration,
    pub poll: Duration,
    pub steps_per_peer: usize,
    pub members: Vec<Member>,
    pub left_out: Vec<LeftOut>,
}
impl Plan {
    pub fn read<T: FnMut() -> Duration>(
        manifest_path: &Path,
        elapsed: &mut T,
    ) -> Result<Self, String> {
        let bytes = read_regular(manifest_path, MAX_MANIFEST_BYTES)?;
        let json = strict_json::parse(
            &bytes,
            Limits {
                max_bytes: MAX_MANIFEST_BYTES,
                max_depth: 4,
                max_items: 1024,
                max_string_bytes: 4096,
            },
        )
        .map_err(debug)?;
        let root = object(
            &json,
            &[
                "schema_version",
                "runtime_ms",
                "poll_ms",
                "steps_per_peer",
                "members",
            ],
        )?;
        if root["schema_version"].as_str() != Some("fa.live-fleet-stop/1") {
            return Err("unsupported live fleet stop schema".into());
        }
        let runtime_ms = number(root, "runtime_ms")?;
        let poll_ms = number(root, "poll_ms")?;
        let steps_per_peer = usize::try_from(number(root, "steps_per_peer")?).map_err(debug)?;
        if runtime_ms == 0
            || runtime_ms > 3_600_000
            || poll_ms == 0
            || poll_ms > 1000
            || poll_ms > runtime_ms
            || steps_per_peer == 0
            || steps_per_peer > MAX_STEPS_PER_PEER
        {
            return Err("invalid live fleet stop timing or step bound".into());
        }
        let runtime = Duration::from_millis(runtime_ms);
        let Json::Array(entries) = &root["members"] else {
            return Err("fleet members must be an array".into());
        };
        if entries.is_empty() || entries.len() > MAX_MEMBERS {
            return Err("fleet requires 1..=64 members".into());
        }
        let mut members = Vec::new();
        members
            .try_reserve_exact(entries.len())
            .map_err(|_| "fleet roster capacity refused")?;
        // Every entry of the fleet file itself is checked first. Only then is a fault of
        // one member's profile that member's own.
        let mut roster = Vec::new();
        let mut ids = BTreeSet::new();
        for entry in entries {
            let fields = object(entry, &["id", "operation", "peer_profile"])?;
            let id = identifier(&fields["id"])?;
            let operation = identifier(&fields["operation"])?;
            if !ids.insert(id) {
                return Err("duplicate fleet member identifier".into());
            }
            roster.push((id, operation, path(&fields["peer_profile"])?));
        }
        let mut left_out = Vec::new();
        let mut known = BTreeSet::new();
        for (id, operation, path) in roster {
            if elapsed() >= runtime {
                return Err("fleet deadline reached during intake; no connection attempted".into());
            }
            // Every file is individually bounded; at most 64 original 16-KiB
            // profiles plus the 128-KiB manifest are read. No live source opens.
            let read = read_regular(&path, MAX_PROFILE_BYTES)
                .and_then(|bytes| Ok((PeerProfile::decode(&bytes)?, bytes)));
            let (peer, bytes) = match read {
                Ok(read) => read,
                Err(error) => {
                    left_out.push(LeftOut {
                        id,
                        operation,
                        fault: Fault::Profile,
                        detail: format!("{}: {error}", path.display()),
                    });
                    continue;
                }
            };
            // Only an exact double is dropped. If two members share the AI or the socket and
            // differ in anything else, one of them is wrong, and nobody here can tell which.
            // Both are tried: a supervisor stops only for a profile that names it exactly.
            if !known.insert((operation, bytes)) {
                left_out.push(LeftOut {
                    id,
                    operation,
                    fault: Fault::Duplicate,
                    detail: format!("{}: an earlier member has the same profile", path.display()),
                });
                continue;
            }
            members.push(Member {
                id,
                operation,
                peer,
            });
        }
        if elapsed() >= runtime {
            return Err("fleet deadline reached during intake; no connection attempted".into());
        }
        members.sort_by_key(|member| member.id);
        left_out.sort_by_key(|member: &LeftOut| member.id);
        Ok(Self {
            runtime,
            poll: Duration::from_millis(poll_ms),
            steps_per_peer,
            members,
            left_out,
        })
    }
}

fn object<'a>(value: &'a Json, fields: &[&str]) -> Result<&'a BTreeMap<String, Json>, String> {
    let Json::Object(object) = value else {
        return Err("fleet profile expects an object".into());
    };
    if object.len() != fields.len() || fields.iter().any(|field| !object.contains_key(*field)) {
        return Err("fleet profile has missing or unsupported fields".into());
    }
    Ok(object)
}
fn number(object: &BTreeMap<String, Json>, field: &str) -> Result<u64, String> {
    object[field]
        .as_u64()
        .ok_or_else(|| format!("{field} must be an unsigned integer"))
}
fn identifier(value: &Json) -> Result<u64, String> {
    let text = value
        .as_str()
        .ok_or("fleet identifiers must be canonical decimal strings")?;
    let value = text.parse::<u64>().map_err(debug)?;
    if value == 0 || value.to_string() != text {
        return Err("fleet identifiers must be nonzero canonical decimal strings".into());
    }
    Ok(value)
}
fn path(value: &Json) -> Result<PathBuf, String> {
    let text = value.as_str().ok_or("peer_profile must be a path")?;
    let path = PathBuf::from(text);
    if !path.is_absolute()
        || text.as_bytes().contains(&0)
        || path
            .components()
            .any(|part| !matches!(part, Component::RootDir | Component::Normal(_)))
    {
        return Err("peer_profile must be an absolute normalized path".into());
    }
    Ok(path)
}
