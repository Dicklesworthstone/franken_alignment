//! The approved packages from outside, against the graph Cargo really reports.
//!
//! Every refusal below starts from the real graph or the real policy, which is admitted, and changes
//! one thing. These tests show that an unapproved package, version, feature, edge or build script is
//! refused. They do not show that an approved package is free of faults.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;

use crate::admission::{Phase, Policy, check, parse_policy};
use crate::external_rows::{check_against_lock, parse_rows, registry_manifest};
use crate::json::{Json, Limits, parse};

const APPLE: &str = "aarch64-apple-darwin";
const LINUX: &str = "x86_64-unknown-linux-gnu";
const INDEX: &str = "registry+https://github.com/rust-lang/crates.io-index";

fn policy_bytes() -> Vec<u8> {
    let root = crate::workspace_root().expect("workspace");
    fs::read(root.join("registry/dependency_policy.json")).expect("policy")
}

fn policy() -> Policy {
    parse_policy(&policy_bytes()).expect("the current policy is complete")
}

fn graph(target: &str) -> String {
    let root = crate::workspace_root().expect("workspace");
    crate::fetch_packages(&root).expect("the approved packages are in Cargo's local store");
    let bytes = crate::collect_metadata(&root, target).expect("real Cargo metadata");
    String::from_utf8(bytes).expect("Cargo writes UTF-8")
}

/// Replaces the first `from` after `anchor`, so that a test cannot pass because nothing changed.
fn change(text: &str, anchor: &str, from: &str, to: &str) -> String {
    let start = text.find(anchor).unwrap_or_else(|| panic!("{anchor}"));
    let at = start + text[start..].find(from).unwrap_or_else(|| panic!("{from}"));
    format!("{}{to}{}", &text[..at], &text[at + from.len()..])
}

fn package(name: &str, version: &str) -> String {
    format!(r#""name":"{name}","version":"{version}","id":"#)
}

fn node(name: &str, version: &str) -> String {
    format!(r#"{{"id":"{INDEX}#{name}@{version}","dependencies":"#)
}

fn assert_refused(text: &str, policy: &Policy, target: &str, phase: Phase, code: &str) {
    let report = check(text.as_bytes(), policy, target).expect("the document is readable");
    assert!(
        report
            .findings
            .iter()
            .any(|finding| finding.phase == phase && finding.code == code),
        "expected [{}] {code}, got {:?}",
        phase.as_str(),
        report.findings
    );
}

#[test]
fn the_real_graph_is_admitted_on_both_targets_and_only_the_mac_has_libc() {
    for (target, outside) in [(APPLE, 9), (LINUX, 8)] {
        let text = graph(target);
        let report = check(text.as_bytes(), &policy(), target).expect("readable");
        assert!(report.is_admitted(), "{target}: {:?}", report.findings);
        let names: BTreeSet<&str> = report
            .inventory
            .iter()
            .filter(|facts| !facts.is_local)
            .map(|facts| facts.name.as_str())
            .collect();
        assert_eq!(names.len(), outside);
        assert_eq!(names.contains("libc"), target == APPLE);

        let root = crate::workspace_root().expect("workspace");
        let document = parse(text.as_bytes(), Limits::default()).expect("readable");
        let packages = document.get("packages").and_then(Json::as_array).unwrap();
        for package in packages {
            if package.get("source").and_then(Json::as_str).is_some() {
                assert_eq!(crate::check_outside_paths(&root, package), Ok(()));
            } else {
                // The same check refuses a package whose files lie in the workspace.
                assert!(crate::check_outside_paths(&root, package).is_err());
            }
        }
    }
}

#[test]
fn another_version_source_or_place_is_refused() {
    let (text, policy) = (graph(LINUX), policy());
    let sha2 = package("sha2", "0.11.3");
    let refused = |text: &str, phase, code| assert_refused(text, &policy, LINUX, phase, code);

    let version = change(&text, &sha2, "0.11.3", "0.11.2");
    refused(&version, Phase::Source, "unsupported_external_admission");
    refused(&version, Phase::Source, "identity_not_reviewed");
    refused(&version, Phase::Inventory, "admitted_row_absent");

    let source = format!(r#""source":"{INDEX}""#);
    let elsewhere = r#""source":"registry+https://example.invalid/index""#;
    let source = change(&text, &sha2, &source, elsewhere);
    refused(&source, Phase::Source, "unsupported_external_admission");

    let place = change(&text, &sha2, "/sha2-0.11.3/Cargo.toml", "/sha2/Cargo.toml");
    refused(&place, Phase::Source, "manifest_path_not_contained");
    let place = change(&text, &sha2, "/sha2-0.11.3/src/lib.rs", "/other/src/lib.rs");
    refused(&place, Phase::Source, "target_src_path_not_contained");
}

#[test]
fn an_extra_feature_edge_or_package_is_refused() {
    let (text, mut policy) = (graph(LINUX), policy());
    let feature = change(
        &text,
        &node("typenum", "1.20.1"),
        r#"["const-generics"]"#,
        r#"["const-generics","strict"]"#,
    );
    assert_refused(
        &feature,
        &policy,
        LINUX,
        Phase::Features,
        "feature_set_mismatch",
    );

    let edge = change(
        &text,
        &node("cfg-if", "1.0.5"),
        r#""deps":[]"#,
        &format!(
            r#""deps":[{{"name":"typenum","pkg":"{INDEX}#typenum@1.20.1","dep_kinds":[{{"kind":null,"target":null}}]}}]"#
        ),
    );
    assert_refused(
        &edge,
        &policy,
        LINUX,
        Phase::Target,
        "edge_outside_target_scope",
    );
    // The same approved edge as a build dependency would run code at build time.
    let build = change(
        &text,
        &node("hybrid-array", "0.4.16"),
        r#""kind":null"#,
        r#""kind":"build""#,
    );
    assert_refused(
        &build,
        &policy,
        LINUX,
        Phase::Target,
        "edge_outside_target_scope",
    );

    // The graph is unchanged. The policy no longer approves one package in it.
    policy.external.retain(|row| row.name != "cfg-if");
    for row in &mut policy.external {
        for scope in row.scopes.values_mut() {
            scope.dependencies.remove("cfg-if");
        }
    }
    assert_refused(
        &text,
        &policy,
        LINUX,
        Phase::Source,
        "unsupported_external_admission",
    );
    assert_refused(
        &text,
        &policy,
        LINUX,
        Phase::Graph,
        "package_outside_workspace",
    );
}

/// Real Cargo, in a copy of the workspace whose manifest asks for one feature more. The lockfile
/// does not record features, so it stays the approved one.
#[test]
fn an_extra_feature_that_leaves_the_lockfile_alone_is_refused_in_a_graph_from_cargo() {
    let root = crate::workspace_root().expect("workspace");
    crate::fetch_packages(&root).expect("the approved packages are in Cargo's local store");
    let folder = std::env::temp_dir().join(format!("fa-extra-feature-{}", std::process::id()));
    fs::create_dir(&folder).expect("a new folder");
    let folder = folder.canonicalize().expect("our own folder");
    for (package, target) in [
        ("crates/fa-reference", "lib.rs"),
        ("crates/fa-journal", "lib.rs"),
        ("xtask", "main.rs"),
    ] {
        let source = folder.join(package).join("src");
        fs::create_dir_all(&source).expect("written");
        fs::write(source.join(target), "").expect("written");
        let manifest = format!("{package}/Cargo.toml");
        fs::copy(root.join(&manifest), folder.join(&manifest)).expect("written");
    }
    for name in ["Cargo.toml", "Cargo.lock"] {
        fs::copy(root.join(name), folder.join(name)).expect("written");
    }
    let manifest = "crates/fa-reference/Cargo.toml";
    let text = fs::read_to_string(root.join(manifest)).expect("manifest");
    let approved = "default-features = false";
    let with = |more: &str| change(&text, "sha2 = ", approved, &format!("{approved}{more}"));
    // The approved line stays as it is, and a section for one platform asks for more.
    let only_on = |system: &str| {
        format!(
            "{text}\n[target.'cfg(target_os = \"{system}\")'.dependencies]\nsha2 = {{ version = \"=0.11.3\", {approved}, features = [\"alloc\"] }}\n"
        )
    };
    let [as_approved, alloc, on_linux, on_macs, zeroize] = [
        with(""),
        with(r#", features = ["alloc"]"#),
        only_on("linux"),
        only_on("macos"),
        with(r#", features = ["zeroize"]"#),
    ]
    .map(|changed| {
        fs::write(folder.join(manifest), changed).expect("written");
        crate::collect_metadata(&folder, LINUX)
    });
    let lock = fs::read(folder.join("Cargo.lock")).expect("lockfile");
    fs::remove_dir_all(&folder).expect("our own folder");

    let policy = policy();
    let as_approved = as_approved.expect("real Cargo metadata");
    let report = check(&as_approved, &policy, LINUX).expect("readable");
    assert!(report.is_admitted(), "{:?}", report.findings);
    // Cargo reports a feature for every platform, wherever it was asked for. So one for
    // Macs alone is refused on Linux as well.
    for graph in [alloc, on_linux, on_macs] {
        let graph = String::from_utf8(graph.expect("Cargo sees nothing wrong")).expect("UTF-8");
        assert_refused(
            &graph,
            &policy,
            LINUX,
            Phase::Features,
            "feature_set_mismatch",
        );
    }
    // This one needs another package. Cargo refuses it itself, because the lockfile is locked.
    assert_says(zeroize, "failed");
    assert_eq!(lock, fs::read(root.join("Cargo.lock")).expect("lockfile"));
}

#[test]
fn a_build_script_macro_or_native_link_nobody_approved_is_refused() {
    let (text, policy) = (graph(LINUX), policy());
    let typenum = package("typenum", "1.20.1");
    for (kind, code) in [
        ("custom-build", "build_script_present"),
        ("proc-macro", "proc_macro_present"),
    ] {
        let changed = change(
            &text,
            &typenum,
            r#""kind":["lib"]"#,
            &format!(r#""kind":["{kind}"]"#),
        );
        assert_refused(&changed, &policy, LINUX, Phase::Build, code);
    }
    let link = change(&text, &typenum, r#""links":null"#, r#""links":"z""#);
    assert_refused(&link, &policy, LINUX, Phase::Build, "native_link_declared");
}

#[test]
fn libc_is_refused_in_a_linux_graph_and_a_row_nothing_uses_is_refused() {
    let mut policy = policy();
    // The graph with libc, judged as the graph of a Linux build.
    let apple = graph(APPLE);
    for (phase, code) in [
        (Phase::Source, "unsupported_external_admission"),
        (Phase::Target, "package_not_admitted_for_target"),
        (Phase::Target, "edge_outside_target_scope"),
        (Phase::Build, "build_script_present"),
    ] {
        assert_refused(&apple, &policy, LINUX, phase, code);
    }

    let libc = policy.external.iter_mut().find(|row| row.name == "libc");
    let scopes = &mut libc.expect("approved for Macs").scopes;
    let scope = scopes[APPLE].clone();
    scopes.insert(LINUX.to_string(), scope);
    assert_refused(
        &graph(LINUX),
        &policy,
        LINUX,
        Phase::Inventory,
        "admitted_row_absent",
    );
}

#[test]
fn a_manifest_that_asks_for_more_than_was_approved_is_refused() {
    let (text, policy) = (graph(LINUX), policy());
    let reference = package("fa-reference", "0.2.0");
    for (from, to) in [
        (r#""req":"=0.11.3""#, r#""req":"^0.11.3""#),
        (
            r#""uses_default_features":false"#,
            r#""uses_default_features":true"#,
        ),
        (r#""optional":false"#, r#""optional":true"#),
    ] {
        assert_refused(
            &change(&text, &reference, from, to),
            &policy,
            LINUX,
            Phase::Build,
            "unadmitted_manifest_dependency",
        );
    }
}

fn rows() -> Json {
    let document = parse(&policy_bytes(), Limits::default()).expect("readable");
    let rows = document
        .get("admission")
        .and_then(|admission| admission.get("external_rows"));
    rows.expect("the policy has the rows").clone()
}

/// The rows after one change to the row of `name`.
fn with(name: &str, change: impl FnOnce(&mut BTreeMap<String, Json>)) -> Result<(), String> {
    let mut rows = rows();
    let Json::Array(list) = &mut rows else {
        panic!("the rows are a list")
    };
    let row = list
        .iter_mut()
        .find(|row| row.get("name").and_then(Json::as_str) == Some(name));
    let Some(Json::Object(row)) = row else {
        panic!("{name} has a row")
    };
    change(row);
    parse_rows(&rows).map(|_| ())
}

fn word(text: &str) -> Json {
    Json::String(text.to_string())
}

fn assert_says<T: std::fmt::Debug>(result: Result<T, String>, cause: &str) {
    let error = result.expect_err(cause);
    assert!(error.contains(cause), "expected {cause:?} in {error:?}");
}

#[test]
fn an_incomplete_undecided_or_contradictory_row_refuses_the_whole_policy() {
    assert_eq!(with("sha2", |_| ()), Ok(()));
    let Json::Array(list) = rows() else {
        panic!("the rows are a list")
    };
    for key in list[0].as_object().unwrap().keys() {
        assert_says(
            with("sha2", |row| {
                row.remove(key);
            }),
            key,
        );
    }
    let set = |key: &str, value: Json| {
        with("sha2", |row| {
            row.insert(key.to_string(), value);
        })
    };
    let some = || Json::Array(vec![word("something")]);
    assert_says(set("decision", word("pending")), "decision");
    assert_says(set("owner", word(" ")), "owner");
    assert_says(set("source", word("registry+x")), "source");
    assert_says(set("checksum", word(&"A".repeat(64))), "checksum");
    assert_says(set("revision", word(&"a".repeat(39))), "revision");
    assert_says(set("targets", Json::Array(Vec::new())), "approves nothing");
    for closure in [
        "build_dependency_closure",
        "proc_macro_closure",
        "native_link_declarations",
        "downloaded_artifacts",
        "build_script_effects",
    ] {
        assert_says(set(closure, some()), closure);
    }
    assert_says(
        with("sha2", |row| {
            let Some(Json::Object(runtime)) = row.get_mut("runtime_closure") else {
                panic!("runtime review")
            };
            runtime.insert("network_files_processes".to_string(), Json::Bool(true));
        }),
        "network_files_processes",
    );
}

#[test]
fn the_approved_build_script_stays_bound_to_its_version_and_target() {
    let scope = |row: &mut BTreeMap<String, Json>, target: &str| {
        let Some(Json::Array(targets)) = row.get_mut("targets") else {
            panic!("targets")
        };
        let Json::Object(mut scope) = targets[0].clone() else {
            panic!("a target")
        };
        scope.insert("target".to_string(), word(target));
        targets.push(Json::Object(scope));
    };
    assert_says(with("libc", |row| scope(row, LINUX)), "may name only");
    assert_says(with("libc", |row| scope(row, APPLE)), "repeats");
    assert_says(
        with("libc", |row| {
            row.insert("version".to_string(), word("0.2.193"));
        }),
        "build_script_effects",
    );
    assert_says(
        with("libc", |row| {
            row.insert("build_script_effects".to_string(), Json::Array(Vec::new()));
        }),
        "build_script_effects",
    );
}

#[test]
fn a_row_has_to_be_needed_unique_and_have_rows_for_what_it_needs() {
    let mut rows = rows();
    let Json::Array(list) = &mut rows else {
        panic!("the rows are a list")
    };
    let known = list.clone();
    list.push(known[0].clone());
    assert_says(parse_rows(&rows), "a second time");

    let Json::Object(mut serde) = known[0].clone() else {
        panic!("a row")
    };
    serde.insert("name".to_string(), word("serde"));
    let mut surplus = known.clone();
    surplus.push(Json::Object(serde));
    assert_says(parse_rows(&Json::Array(surplus)), "`serde` is neither");

    let without = |name: &str| {
        let rest = known
            .iter()
            .filter(|row| row.get("name").and_then(Json::as_str) != Some(name));
        parse_rows(&Json::Array(rest.cloned().collect()))
    };
    assert_says(without("typenum"), "needs `typenum`");
    assert_says(without("libc"), "needs `libc`");
}

#[test]
fn the_rows_and_the_lockfile_have_to_agree_exactly() {
    let rows = policy().external;
    let lock = crate::APPROVED_LOCK;
    assert_eq!(check_against_lock(&rows, lock), Ok(()));
    let sha2 = r#"name = "sha2""#;
    for (from, to) in [
        ("0.11.3", "0.11.2"),
        ("820083d4", "820083d5"),
        ("crates.io-index", "other-index"),
        (r#" "cfg-if","#, ""),
    ] {
        let changed = change(lock, sha2, from, to);
        assert_says(check_against_lock(&rows, &changed), "differ on `sha2`");
    }
    let extra = format!(
        "{lock}\n[[package]]\nname = \"zeroize\"\nversion = \"1.8.0\"\nsource = \"{INDEX}\"\n"
    );
    assert_says(check_against_lock(&rows, &extra), "no row for `zeroize`");
    assert_says(
        check_against_lock(&rows, &change(lock, sha2, sha2, r#"name = "sha3""#)),
        "no such package",
    );
}

#[test]
fn the_lockfile_in_the_workspace_has_to_be_the_approved_one() {
    let folder = std::env::temp_dir().join(format!("fa-approved-lock-{}", std::process::id()));
    fs::create_dir(&folder).expect("a new folder");
    let verdict = |text: &str| {
        fs::write(folder.join("Cargo.lock"), text).expect("written");
        crate::check_lock(&folder)
    };
    let approved = verdict(crate::APPROVED_LOCK);
    let changed = verdict(&change(
        crate::APPROVED_LOCK,
        "sha2",
        "820083d4",
        "820083d5",
    ));
    fs::remove_dir_all(&folder).expect("our own folder");
    assert_eq!(approved, Ok(()));
    assert_says(changed, "differs from the approved one");
}

#[test]
fn only_cargos_own_registry_folder_counts_as_a_registry_package() {
    let manifest = |path: &str| registry_manifest(path, "sha2", "0.11.3");
    let good = "/home/u/.cargo/registry/src/index.crates.io-1/sha2-0.11.3/Cargo.toml";
    assert_eq!(manifest(good), Ok("sha2-0.11.3/Cargo.toml".to_string()));
    for bad in [
        "home/registry/src/i/sha2-0.11.3/Cargo.toml",
        "/home/registry/src/../sha2-0.11.3/Cargo.toml",
        "/home/registry/src/i/sha2-0.11.2/Cargo.toml",
        "/home/registry/src/i/sha2-0.11.3/other/Cargo.toml",
        "/work/vendor/sha2-0.11.3/Cargo.toml",
    ] {
        assert!(manifest(bad).is_err(), "{bad}");
    }
}
