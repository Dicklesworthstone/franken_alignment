//! What a package of Asupersync or the FrankenSuite would bring along (FA-053).
//!
//! `tools/foundation_closures/collect.py` lets Cargo resolve the graph of every package
//! that plan section 5 wants to use, and writes `registry/foundation_closures.json`. The
//! repositories are not here when the official check runs. So this module cannot collect
//! the graphs again. It checks that the file leaves nothing out: every foundation the
//! policy names, both targets, every fact about every package, an owner and a decision.
//! What stands in the way of a selection it works out itself and compares.
//!
//! Nothing in the file admits a package. That takes a row in the policy, a lockfile that
//! somebody approved, and the checks of `admission.rs`.

use std::collections::{BTreeMap, BTreeSet};

use crate::admission_contract::{
    array, exact_keys, exact_text, field, lower_hex, nonblank, object, string_set,
};
use crate::external_rows::REGISTRY;
use crate::json::Json;

pub const FILE: &str = "registry/foundation_closures.json";

/// Asupersync is the only runtime (plan section 2.1). Rayon starts threads of its own.
const EXECUTORS: [&str; 7] = [
    "async-executor",
    "async-global-executor",
    "async-std",
    "rayon",
    "rayon-core",
    "smol",
    "tokio",
];

/// What somebody has to answer for before a selection may come in.
const OBSTACLES: [&str; 5] = [
    "second_executor",
    "foreign_code",
    "build_script",
    "proc_macro",
    "outside_without_approval",
];

type Object = BTreeMap<String, Json>;

/// One package at one version from one place.
struct Package<'a> {
    name: &'a str,
    outside: bool,
    /// In the order of `OBSTACLES`.
    obstacles: [bool; 5],
}

fn package<'a>(
    row: &'a Object,
    path: &str,
    foundations: &BTreeSet<String>,
    approved: &BTreeSet<(&str, &str, &str)>,
) -> Result<(&'a str, Package<'a>), String> {
    exact_keys(
        row,
        path,
        &[
            "id",
            "name",
            "version",
            "source",
            "checksum",
            "build_script",
            "proc_macro",
            "native_library",
            "forbids_unsafe",
        ],
    )?;
    let word = |name: &str| nonblank(field(row, name, path)?, &format!("{path}.{name}"));
    let flag = |name: &str| {
        field(row, name, path)?
            .as_bool()
            .ok_or_else(|| format!("{path}.{name} must be true or false"))
    };
    let (id, name, version, source) = (
        word("id")?,
        word("name")?,
        word("version")?,
        word("source")?,
    );
    let checksum = field(row, "checksum", path)?;
    let outside = source == REGISTRY;
    let expected = if outside {
        if !checksum.as_str().is_some_and(|sum| lower_hex(sum, 64)) {
            return Err(format!("{path}.checksum must be a SHA-256 of the download"));
        }
        format!("{name} {version}")
    } else {
        let (place, revision) = source
            .strip_prefix("git+https://github.com/")
            .and_then(|rest| rest.rsplit_once('#'))
            .filter(|(_, revision)| lower_hex(revision, 40))
            .ok_or_else(|| format!("{path}.source names no place and exact revision"))?;
        // Otherwise a stranger's repository would not count as outside.
        let place = place.split('?').next().unwrap_or(place);
        let place = place.strip_suffix(".git").unwrap_or(place);
        if !foundations.contains(place) {
            return Err(format!("{path}.source: `{place}` is no foundation"));
        }
        if *checksum != Json::Null {
            return Err(format!("{path}.checksum: a revision has none"));
        }
        format!("{name} {version} at {}", &revision[..9])
    };
    if id != expected {
        return Err(format!("{path}.id must be `{expected}`, found `{id}`"));
    }
    // Unknown is allowed here and only here: the graph does not need the sources.
    match field(row, "forbids_unsafe", path)? {
        Json::Bool(_) => {}
        Json::Null if !outside => {}
        _ => return Err(format!("{path}.forbids_unsafe must be true or false")),
    }
    let executor = EXECUTORS.contains(&name);
    let native = match field(row, "native_library", path)? {
        Json::Null => false,
        library => {
            nonblank(library, &format!("{path}.native_library"))?;
            true
        }
    };
    Ok((
        id,
        Package {
            name,
            outside,
            obstacles: [
                executor,
                !executor && (native || name == "libc" || name.ends_with("-sys")),
                flag("build_script")?,
                flag("proc_macro")?,
                outside
                    && !approved.contains(&(name, version, checksum.as_str().unwrap_or_default())),
            ],
        },
    ))
}

/// The packages that the policy approves already: name, version and checksum.
fn approved(policy: &Object) -> Result<BTreeSet<(&str, &str, &str)>, String> {
    let admission = object(field(policy, "admission", "$")?, "$.admission")?;
    let path = "$.admission.external_rows";
    array(field(admission, "external_rows", "$.admission")?, path)?
        .iter()
        .map(|row| {
            let row = object(row, path)?;
            Ok((
                nonblank(field(row, "name", path)?, path)?,
                nonblank(field(row, "version", path)?, path)?,
                nonblank(field(row, "checksum", path)?, path)?,
            ))
        })
        .collect()
}

/// The package names per obstacle, as they follow from the table.
fn obstacles(closure: &Object, packages: &BTreeMap<&str, Package<'_>>) -> [BTreeSet<String>; 5] {
    let mut found: [BTreeSet<String>; 5] = Default::default();
    for package in closure.keys().filter_map(|id| packages.get(id.as_str())) {
        for (names, stands) in found.iter_mut().zip(package.obstacles) {
            if stands {
                names.insert(package.name.to_owned());
            }
        }
    }
    found
}

/// Compares the inventory with the policy and with itself.
pub fn check(policy: &Json, inventory: &Json) -> Result<String, String> {
    let policy = object(policy, "$")?;
    let root = object(inventory, "$")?;
    exact_keys(
        root,
        "$",
        &[
            "schema",
            "collected_on",
            "collected_by",
            "cargo",
            "repositories",
            "selections",
            "packages",
        ],
    )?;
    exact_text(root, "schema", "fa.foundation-closures/1", "$")?;
    for name in ["collected_on", "collected_by", "cargo"] {
        nonblank(field(root, name, "$")?, &format!("$.{name}"))?;
    }

    let foundations = string_set(policy, "foundation_repositories", "$")?;
    let repositories = object(field(root, "repositories", "$")?, "$.repositories")?;
    if !repositories.keys().eq(foundations.iter()) {
        return Err("$.repositories must be the foundations that the policy names".to_owned());
    }
    for (name, revision) in repositories {
        let path = format!("$.repositories.{name}");
        if !lower_hex(nonblank(revision, &path)?, 40) {
            return Err(format!("{path} must be an exact revision"));
        }
    }

    let approved = approved(policy)?;
    let mut packages = BTreeMap::new();
    for (index, row) in array(field(root, "packages", "$")?, "$.packages")?
        .iter()
        .enumerate()
    {
        let path = format!("$.packages[{index}]");
        let (id, package) = package(object(row, &path)?, &path, &foundations, &approved)?;
        if packages.insert(id, package).is_some() {
            return Err(format!("{path} lists `{id}` a second time"));
        }
    }

    let admission = object(field(policy, "admission", "$")?, "$.admission")?;
    let targets: BTreeSet<&str> = array(
        field(admission, "target_profiles", "$.admission")?,
        "$.admission.target_profiles",
    )?
    .iter()
    .filter_map(|profile| profile.get("target").and_then(Json::as_str))
    .collect();
    let mut seen: BTreeMap<(&str, String), BTreeSet<&str>> = BTreeMap::new();
    let mut covered = BTreeSet::new();
    let mut used = BTreeSet::new();
    let mut nothing_outside = BTreeSet::new();
    for (index, row) in array(field(root, "selections", "$")?, "$.selections")?
        .iter()
        .enumerate()
    {
        let path = format!("$.selections[{index}]");
        let row = object(row, &path)?;
        exact_keys(
            row,
            &path,
            &[
                "package",
                "repository",
                "features",
                "target",
                "wanted_for",
                "owner",
                "decision",
                "in_the_way",
                "closure",
            ],
        )?;
        let word = |name: &str| nonblank(field(row, name, &path)?, &format!("{path}.{name}"));
        let (package, repository, target) =
            (word("package")?, word("repository")?, word("target")?);
        word("wanted_for")?;
        word("owner")?;
        exact_text(row, "decision", "not_admitted", &path)?;
        let revision = repositories
            .get(repository)
            .and_then(Json::as_str)
            .ok_or_else(|| format!("{path}.repository `{repository}` is no foundation"))?;
        let features = match field(row, "features", &path)? {
            Json::String(word) if word == "default" => "default".to_owned(),
            Json::String(_) => {
                return Err(format!("{path}.features must be a list or `default`"));
            }
            _ => {
                let names = string_set(row, "features", &format!("{path}.features"))?;
                format!("{names:?}")
            }
        };
        if !targets.contains(target) {
            return Err(format!("{path}.target `{target}` is not in the policy"));
        }
        if !seen.entry((package, features)).or_default().insert(target) {
            return Err(format!("{path} lists `{package}` a second time"));
        }

        let closure = object(field(row, "closure", &path)?, &format!("{path}.closure"))?;
        let itself = format!(" at {}", &revision[..9]);
        let mut found_itself = false;
        for id in closure.keys() {
            let member = packages
                .get(id.as_str())
                .ok_or_else(|| format!("{path}.closure: nothing is known about `{id}`"))?;
            // Every feature by name, or an empty list. A missing list is an error.
            string_set(closure, id, &format!("{path}.closure.{id}"))?;
            found_itself |= member.name == package && id.ends_with(&itself);
            used.insert(id.as_str());
        }
        if !found_itself {
            return Err(format!(
                "{path}.closure does not hold `{package}` from {repository} at its revision"
            ));
        }
        if closure.keys().all(|id| !packages[id.as_str()].outside) {
            nothing_outside.insert(package);
        }

        let claimed_path = format!("{path}.in_the_way");
        let claimed = object(field(row, "in_the_way", &path)?, &claimed_path)?;
        exact_keys(claimed, &claimed_path, &OBSTACLES)?;
        for (name, expected) in OBSTACLES.iter().zip(obstacles(closure, &packages)) {
            let path = format!("{claimed_path}.{name}");
            if string_set(claimed, name, &path)? != expected {
                return Err(format!("{path} must be {expected:?}"));
            }
        }
        covered.insert(repository);
    }
    if let Some(name) = repositories
        .keys()
        .find(|name| !covered.contains(name.as_str()))
    {
        return Err(format!("Nothing was selected from {name}"));
    }
    if let Some(((package, features), _)) = seen.iter().find(|(_, found)| **found != targets) {
        return Err(format!(
            "{package} {features} is not listed for every target"
        ));
    }
    if let Some(id) = packages.keys().find(|id| !used.contains(*id)) {
        return Err(format!("$.packages: no selection needs `{id}`"));
    }
    Ok(format!(
        "{} selections from {} foundations on {} targets, {} packages; without anything from outside: {}; none is admitted",
        seen.len(),
        repositories.len(),
        targets.len(),
        packages.len(),
        nothing_outside.into_iter().collect::<Vec<_>>().join(", ")
    ))
}
