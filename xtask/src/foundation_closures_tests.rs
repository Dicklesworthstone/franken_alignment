//! Every refusal starts from the real inventory, which is accepted, and changes one thing.

use std::collections::BTreeMap;
use std::fs;

use crate::foundation_closures::{FILE, check};
use crate::json::{Json, Limits, parse};

fn read(file: &str) -> Json {
    let root = crate::workspace_root().expect("actual invocation workspace");
    let bytes = fs::read(root.join(file)).expect("a file of the workspace");
    parse(&bytes, Limits::default()).expect("valid JSON")
}

fn object(value: &mut Json) -> &mut BTreeMap<String, Json> {
    match value {
        Json::Object(object) => object,
        other => panic!("an object, not {}", other.kind()),
    }
}

fn list<'a>(root: &'a mut Json, name: &str) -> &'a mut Vec<Json> {
    match object(root).get_mut(name) {
        Some(Json::Array(list)) => list,
        _ => panic!("no list `{name}`"),
    }
}

fn word(text: &str) -> Json {
    Json::String(text.to_owned())
}

/// The first row of `list` in which `name` has this value.
fn row<'a>(root: &'a mut Json, rows: &str, name: &str, value: &str) -> &'a mut Json {
    list(root, rows)
        .iter_mut()
        .find(|row| row.get(name).and_then(Json::as_str) == Some(value))
        .unwrap_or_else(|| panic!("no row with {name} = {value}"))
}

#[test]
fn the_real_inventory_covers_every_foundation_and_nothing_in_it_is_admitted() {
    let summary = check(
        &read("registry/dependency_policy.json"),
        &read("registry/foundation_closures.json"),
    )
    .expect("the inventory matches the policy");
    assert!(
        summary.starts_with("22 selections from 9 foundations on 2 targets, "),
        "{summary}"
    );
    assert!(
        summary.ends_with(
            "without anything from outside: fnp-ndarray, franken_markdown; none is admitted"
        ),
        "{summary}"
    );
    assert_eq!(FILE, "registry/foundation_closures.json");
}

type Change = fn(&mut Json);

#[test]
fn a_gap_a_wrong_name_or_a_hidden_fact_is_refused() {
    let policy = read("registry/dependency_policy.json");
    let inventory = read(FILE);
    let same = |changes: Change| {
        let mut changed = inventory.clone();
        changes(&mut changed);
        assert_ne!(changed, inventory, "nothing was changed");
        check(&policy, &changed).expect_err("one change is one too many")
    };
    let cases: [(&str, Change, &str); 22] = [
        (
            "C and assembly that nobody mentions",
            |root| {
                let row = object(row(root, "packages", "name", "blake3"));
                row.insert("other_languages".to_owned(), Json::Array(Vec::new()));
                row.insert("build_tools".to_owned(), Json::Array(Vec::new()));
            },
            "in_the_way.foreign_code must be",
        ),
        (
            "C in a package that had none",
            |root| {
                let row = object(row(root, "packages", "name", "portable-atomic"));
                row.insert("other_languages".to_owned(), Json::Array(vec![word("C")]));
            },
            "in_the_way.foreign_code must be",
        ),
        (
            "a framework of a Mac that nobody mentions",
            |root| {
                let row = object(row(root, "packages", "name", "objc2-io-kit"));
                row.insert("links".to_owned(), Json::Array(Vec::new()));
            },
            "in_the_way.foreign_code must be",
        ),
        (
            "a reach with a name that nobody knows",
            |root| {
                let row = object(row(root, "packages", "name", "slab"));
                row.insert("code_for".to_owned(), Json::Array(vec![word("network")]));
            },
            "code_for: `network` is none of",
        ),
        (
            "nobody looked at what the build script can reach",
            |root| {
                let row = object(row(root, "packages", "name", "portable-atomic"));
                row.remove("build_script_code_for");
            },
            "missing fields [build_script_code_for]",
        ),
        (
            "nobody owns it",
            |root| {
                let row = row(root, "selections", "package", "asupersync");
                object(row).insert("owner".to_owned(), word(" "));
            },
            "owner must not be blank",
        ),
        (
            "nobody decided",
            |root| {
                let row = row(root, "selections", "package", "asupersync");
                object(row).remove("decision");
            },
            "missing fields [decision]",
        ),
        (
            "it claims to be admitted",
            |root| {
                let row = row(root, "selections", "package", "fnp-ndarray");
                object(row).insert("decision".to_owned(), word("admitted"));
            },
            "decision must be `not_admitted`",
        ),
        (
            "one target is missing",
            |root| {
                let rows = list(root, "selections");
                let at = rows
                    .iter()
                    .position(|row| {
                        row.get("package").and_then(Json::as_str) == Some("fnp-ndarray")
                    })
                    .expect("a selection");
                rows.remove(at);
            },
            "fnp-ndarray {} is not listed for every target",
        ),
        (
            "one foundation is missing",
            |root| {
                list(root, "selections").retain(|row| {
                    row.get("repository").and_then(Json::as_str)
                        != Some("Dicklesworthstone/frankentorch")
                });
            },
            "Nothing was selected from Dicklesworthstone/frankentorch",
        ),
        (
            "a revision that moves",
            |root| {
                let repositories = object(root).get_mut("repositories").expect("a map");
                object(repositories)
                    .insert("Dicklesworthstone/asupersync".to_owned(), word("main"));
            },
            "must be an exact revision",
        ),
        (
            "a build script that nobody mentions",
            |root| {
                let row = row(root, "packages", "name", "portable-atomic");
                object(row).insert("build_script".to_owned(), Json::Bool(false));
            },
            "in_the_way.build_script must be",
        ),
        (
            "a macro that nobody mentions",
            |root| {
                let row = row(root, "packages", "name", "serde_derive");
                object(row).insert("proc_macro".to_owned(), Json::Bool(false));
            },
            "in_the_way.proc_macro must be",
        ),
        (
            "a fact that was not looked at",
            |root| {
                let row = row(root, "packages", "name", "portable-atomic");
                object(row).remove("native_library");
            },
            "missing fields [native_library]",
        ),
        (
            "an outside package without a checksum",
            |root| {
                let row = row(root, "packages", "name", "slab");
                object(row).insert("checksum".to_owned(), Json::Null);
            },
            "checksum must be a SHA-256",
        ),
        (
            "an outside package that passes for one of the repositories",
            |root| {
                let from = "git+https://github.com/Dicklesworthstone/asupersync";
                let row = object(row(root, "packages", "name", "slab"));
                row.insert(
                    "source".to_owned(),
                    word(&format!("{from}#{}", "a".repeat(40))),
                );
                row.insert("checksum".to_owned(), Json::Null);
            },
            "at aaaaaaaaa`, found `slab",
        ),
        (
            "a repository that is no foundation",
            |root| {
                let from = "git+https://github.com/somebody-else/slab";
                let row = object(row(root, "packages", "name", "slab"));
                row.insert(
                    "source".to_owned(),
                    word(&format!("{from}#{}", "a".repeat(40))),
                );
                row.insert("checksum".to_owned(), Json::Null);
            },
            "`somebody-else/slab` is no foundation",
        ),
        (
            "an approved name and version with another content",
            |root| {
                // The inventory also holds 1.0.4, which nobody approved.
                let row = object(row(root, "packages", "id", "cfg-if 1.0.5"));
                row.insert("checksum".to_owned(), word(&"0".repeat(64)));
            },
            "outside_without_approval must be",
        ),
        (
            "the package of the same name from somewhere else",
            |root| {
                let row = object(row(root, "selections", "package", "fnp-ndarray"));
                row.insert(
                    "repository".to_owned(),
                    word("Dicklesworthstone/asupersync"),
                );
            },
            "does not hold `fnp-ndarray` from Dicklesworthstone/asupersync at its revision",
        ),
        (
            "features that nobody listed",
            |root| {
                let row = object(row(root, "selections", "package", "fnp-ndarray"));
                let closure = object(row.get_mut("closure").expect("a closure"));
                let id = closure.keys().next().expect("itself").clone();
                closure.insert(id, Json::Null);
            },
            "must be an array",
        ),
        (
            "a member that the table does not know",
            |root| {
                list(root, "packages")
                    .retain(|row| row.get("name").and_then(Json::as_str) != Some("slab"));
            },
            "nothing is known about `slab",
        ),
        (
            "a package that nothing needs",
            |root| {
                let row = row(root, "packages", "name", "slab").clone();
                list(root, "packages").push(row);
                let row = object(list(root, "packages").last_mut().expect("just added"));
                row.insert("name".to_owned(), word("left-over"));
                row.insert("version".to_owned(), word("1.0.0"));
                row.insert("id".to_owned(), word("left-over 1.0.0"));
            },
            "no selection needs `left-over 1.0.0`",
        ),
    ];
    for (label, changes, cause) in cases {
        let refusal = same(changes);
        assert!(refusal.contains(cause), "{label}: {refusal}");
    }
}

#[test]
fn a_foundation_that_the_policy_adds_needs_an_inventory_first() {
    let mut policy = read("registry/dependency_policy.json");
    let inventory = read(FILE);
    list(&mut policy, "foundation_repositories").push(word("Dicklesworthstone/another"));
    assert_eq!(
        check(&policy, &inventory),
        Err("$.repositories must be the foundations that the policy names".to_owned())
    );
}

/// An approval takes a package off the list of those that wait for one.
#[test]
fn what_waits_for_approval_follows_from_the_rows_of_the_policy() {
    let mut policy = read("registry/dependency_policy.json");
    let inventory = read(FILE);
    let admission = object(&mut policy).get_mut("admission").expect("a policy");
    list(admission, "external_rows")
        .retain(|row| row.get("name").and_then(Json::as_str) != Some("cfg-if"));
    let refusal = check(&policy, &inventory).expect_err("cfg-if is no longer approved");
    assert!(
        refusal.contains("outside_without_approval must be") && refusal.contains("cfg-if"),
        "{refusal}"
    );
}
