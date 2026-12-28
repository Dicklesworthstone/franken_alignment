//! Reviewed rows for packages from outside the workspace (FA-053, FA-054).
//!
//! A package from outside is built only when three things agree: the approved
//! lockfile text in `main.rs`, a complete row in
//! `registry/dependency_policy.json`, and the graph Cargo reports for each
//! target. This module reads the rows and compares them with the lockfile.
//! `admission.rs` compares them with the graph.
//!
//! A row records a person's decision. It does not show that a package is free
//! of faults. Cargo compares a download with the checksum when it unpacks it;
//! an unpacked copy that somebody changed later on the build machine is not
//! found here, just as a changed Cargo or compiler is not.

use std::collections::{BTreeMap, BTreeSet};

use crate::admission_contract::{
    CONSTITUTION, array, exact_keys, exact_text, field, lower_hex, nonblank, object, string_set,
    text,
};
use crate::json::Json;

/// The only place packages may come from.
pub const REGISTRY: &str = "registry+https://github.com/rust-lang/crates.io-index";

/// The packages the project's owner approved. Every other row has to be needed by one of them.
pub const APPROVED: [&str; 2] = ["libc", "sha2"];

/// The one build script a person read and approved, and the one target it may run for.
const BUILD_SCRIPTS: [(&str, &str, &str); 1] = [("libc", "0.2.192", "aarch64-apple-darwin")];

const ROW_FIELDS: [&str; 17] = [
    "name",
    "version",
    "source",
    "revision",
    "checksum",
    "targets",
    "build_dependency_closure",
    "proc_macro_closure",
    "runtime_closure",
    "native_link_declarations",
    "build_script_effects",
    "downloaded_artifacts",
    "direct_reason",
    "owner",
    "decision",
    "decision_date",
    "evidence",
];

/// Closures that have to be empty: nobody has reviewed a package that needs them.
const EMPTY_CLOSURES: [&str; 4] = [
    "build_dependency_closure",
    "proc_macro_closure",
    "native_link_declarations",
    "downloaded_artifacts",
];

/// What one row permits on one target.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Scope {
    /// Exactly the features that may be active.
    pub features: BTreeSet<String>,
    /// Exactly the packages it may depend on, by name. Names are unique among the rows.
    pub dependencies: BTreeSet<String>,
}

/// One approved package from outside the workspace.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExternalRow {
    pub name: String,
    pub version: String,
    pub source: String,
    pub checksum: String,
    pub owner: String,
    /// A target that is absent here is not approved.
    pub scopes: BTreeMap<String, Scope>,
    /// Whether its build script was read and approved.
    pub build_script: bool,
}

/// Reads `external_rows`. Every field is required, and a row that is incomplete or undecided is an
/// error for the whole policy, never a row that is skipped.
pub fn parse_rows(value: &Json) -> Result<Vec<ExternalRow>, String> {
    let path = "$.admission.external_rows";
    let mut rows: Vec<ExternalRow> = Vec::new();
    for (index, row) in array(value, path)?.iter().enumerate() {
        let path = format!("{path}[{index}]");
        let row = parse_row(object(row, &path)?, &path)?;
        if rows.iter().any(|known| known.name == row.name) {
            return Err(format!("{path} lists `{}` a second time", row.name));
        }
        rows.push(row);
    }
    for row in &rows {
        for (target, scope) in &row.scopes {
            for dependency in &scope.dependencies {
                if !rows
                    .iter()
                    .any(|other| &other.name == dependency && other.scopes.contains_key(target))
                {
                    return Err(format!(
                        "{path}: `{}` needs `{dependency}` on {target}, and no row approves that",
                        row.name
                    ));
                }
            }
        }
    }
    let mut needed: BTreeSet<&str> = APPROVED.into();
    loop {
        let more: BTreeSet<&str> = rows
            .iter()
            .filter(|row| needed.contains(row.name.as_str()))
            .flat_map(|row| row.scopes.values())
            .flat_map(|scope| scope.dependencies.iter().map(String::as_str))
            .filter(|name| !needed.contains(name))
            .collect();
        if more.is_empty() {
            break;
        }
        needed.extend(more);
    }
    if let Some(row) = rows.iter().find(|row| !needed.contains(row.name.as_str())) {
        return Err(format!(
            "{path}: `{}` is neither approved by the owner nor needed by a package that is",
            row.name
        ));
    }
    Ok(rows)
}

fn parse_row(row: &BTreeMap<String, Json>, path: &str) -> Result<ExternalRow, String> {
    exact_keys(row, path, &ROW_FIELDS)?;
    let word = |name: &str| nonblank(field(row, name, path)?, &format!("{path}.{name}"));
    let (name, version) = (word("name")?, word("version")?);
    exact_text(row, "source", REGISTRY, path)?;
    for (name, digits) in [("revision", 40), ("checksum", 64)] {
        if !lower_hex(word(name)?, digits) {
            return Err(format!(
                "{path}.{name} must be exactly {digits} lowercase hexadecimal digits"
            ));
        }
    }
    word("direct_reason")?;
    word("decision_date")?;
    exact_text(row, "decision", crate::admission::DECISION_ADMITTED, path)?;
    let evidence = string_set(row, "evidence", &format!("{path}.evidence"))?;
    for required in ["Cargo.lock", CONSTITUTION] {
        if !evidence.contains(required) {
            return Err(format!("{path}.evidence is missing required `{required}`"));
        }
    }
    for name in EMPTY_CLOSURES {
        if !string_set(row, name, &format!("{path}.{name}"))?.is_empty() {
            return Err(format!("{path}.{name} must be empty"));
        }
    }
    check_runtime(row, path)?;

    let mut scopes = BTreeMap::new();
    let targets_path = format!("{path}.targets");
    for (index, scope) in array(field(row, "targets", path)?, &targets_path)?
        .iter()
        .enumerate()
    {
        let path = format!("{targets_path}[{index}]");
        let scope = object(scope, &path)?;
        exact_keys(
            scope,
            &path,
            &["target", "features", "default_features", "dependencies"],
        )?;
        let target = nonblank(field(scope, "target", &path)?, &format!("{path}.target"))?;
        let features = string_set(scope, "features", &format!("{path}.features"))?;
        let default = field(scope, "default_features", &path)?.as_bool();
        if default != Some(features.contains("default")) {
            return Err(format!(
                "{path}.default_features must say whether `features` lists `default`"
            ));
        }
        let dependencies = string_set(scope, "dependencies", &format!("{path}.dependencies"))?;
        let scope = Scope {
            features,
            dependencies,
        };
        if scopes.insert(target.to_string(), scope).is_some() {
            return Err(format!("{path}.target repeats `{target}`"));
        }
    }
    if scopes.is_empty() {
        return Err(format!(
            "{targets_path} is empty; a row without a target approves nothing"
        ));
    }

    let script = BUILD_SCRIPTS
        .iter()
        .find(|(known, at, _)| (*known, *at) == (name, version));
    let effects_path = format!("{path}.build_script_effects");
    let effects = string_set(row, "build_script_effects", &effects_path)?;
    if effects.is_empty() == script.is_some() {
        return Err(format!(
            "{effects_path} must describe the build script of a package approved to have one, and \
             be empty for every other package"
        ));
    }
    if let Some((_, _, target)) = script
        && !scopes.keys().eq([target])
    {
        return Err(format!("{targets_path} may name only {target}"));
    }
    Ok(ExternalRow {
        name: name.to_string(),
        version: version.to_string(),
        source: REGISTRY.to_string(),
        checksum: word("checksum")?.to_string(),
        owner: word("owner")?.to_string(),
        scopes,
        build_script: script.is_some(),
    })
}

/// What the package's own code can reach, as the reviewer found it. Reaching the network, files or
/// other programs at run time would need a decision of its own.
fn check_runtime(row: &BTreeMap<String, Json>, path: &str) -> Result<(), String> {
    let path = format!("{path}.runtime_closure");
    let runtime = object(field(row, "runtime_closure", &path)?, &path)?;
    exact_keys(
        runtime,
        &path,
        &["unsafe_code", "network_files_processes", "review"],
    )?;
    if field(runtime, "unsafe_code", &path)?.as_bool().is_none() {
        return Err(format!("{path}.unsafe_code must be true or false"));
    }
    if field(runtime, "network_files_processes", &path)?.as_bool() != Some(false) {
        return Err(format!("{path}.network_files_processes must be false"));
    }
    nonblank(field(runtime, "review", &path)?, &format!("{path}.review"))?;
    Ok(())
}

/// One package of the lockfile that comes from outside.
#[derive(Debug, Default, PartialEq, Eq)]
struct Locked {
    version: String,
    source: String,
    checksum: String,
    dependencies: BTreeSet<String>,
}

fn locked_packages(lock: &str) -> BTreeMap<String, Locked> {
    let mut packages = BTreeMap::new();
    for block in lock.split("[[package]]").skip(1) {
        let value = |key: &str| {
            block
                .lines()
                .find_map(|line| line.trim().strip_prefix(key)?.strip_prefix(" = "))
                .map(|value| value.trim_matches('"').to_string())
        };
        let Some(source) = value("source") else {
            continue;
        };
        let dependencies = block
            .split_once("dependencies = [")
            .and_then(|(_, list)| list.split_once(']'))
            .map(|(list, _)| list.split('"').skip(1).step_by(2))
            .into_iter()
            .flatten()
            .map(str::to_string)
            .collect();
        packages.insert(
            value("name").unwrap_or_default(),
            Locked {
                version: value("version").unwrap_or_default(),
                source,
                checksum: value("checksum").unwrap_or_default(),
                dependencies,
            },
        );
    }
    packages
}

/// The rows and the lockfile have to name the same packages with the same version, source, checksum
/// and dependencies. The lockfile covers all targets at once, so the rows' targets are joined.
pub fn check_against_lock(rows: &[ExternalRow], lock: &str) -> Result<(), String> {
    let mut locked = locked_packages(lock);
    for row in rows {
        let described = Locked {
            version: row.version.clone(),
            source: row.source.clone(),
            checksum: row.checksum.clone(),
            dependencies: row
                .scopes
                .values()
                .flat_map(|scope| scope.dependencies.iter().cloned())
                .collect(),
        };
        let Some(found) = locked.remove(&row.name) else {
            return Err(format!(
                "$.admission.external_rows approves `{}`, and the approved lockfile has no such package",
                row.name
            ));
        };
        if found != described {
            return Err(format!(
                "$.admission.external_rows and the approved lockfile differ on `{}`: {described:?} and {found:?}",
                row.name
            ));
        }
    }
    match locked.keys().next() {
        None => Ok(()),
        Some(name) => Err(format!(
            "$.admission.external_rows has no row for `{name}`, which the approved lockfile contains"
        )),
    }
}

/// The part of a manifest path that identifies the package, when the path has the form in which
/// Cargo unpacks a registry package: `…/registry/src/<index>/<name>-<version>/Cargo.toml`.
pub fn registry_manifest(path: &str, name: &str, version: &str) -> Result<String, String> {
    let folder = format!("{name}-{version}");
    let parts: Vec<&str> = path.split('/').collect();
    if !path.starts_with('/') || parts.iter().any(|part| *part == ".." || *part == ".") {
        return Err("the path is not absolute and normal".to_string());
    }
    match parts.as_slice() {
        [.., "registry", "src", _, found, "Cargo.toml"] if **found == folder => {
            Ok(format!("{folder}/Cargo.toml"))
        }
        _ => Err(format!(
            "it is not Cargo's unpacked registry folder of `{folder}`"
        )),
    }
}

/// Reads the owner's list and refuses any other than the two approved packages.
pub fn check_exceptions(root: &BTreeMap<String, Json>) -> Result<(), String> {
    let path = "$.external_exceptions";
    let names = array(field(root, "external_exceptions", "$")?, path)?
        .iter()
        .map(|name| text(name, path))
        .collect::<Result<Vec<_>, _>>()?;
    if names != APPROVED {
        return Err(format!(
            "{path} must be exactly the packages the owner approved, {APPROVED:?}, found {names:?}"
        ));
    }
    Ok(())
}
