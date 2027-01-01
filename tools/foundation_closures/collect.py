#!/usr/bin/env python3
"""What would come into the build with a package of Asupersync or the FrankenSuite?

    collect.py REPOSITORIES WORK OUT.json [EARLIER.json]

REPOSITORIES is the folder that holds the checkouts. WORK is an empty or new folder for the manifests.
For every selection below, Cargo resolves the whole graph at the newest published revision, for both
targets. With EARLIER.json it takes the revisions of that inventory instead. OUT.json lists every package
with its source, checksum, features, build script, procedural macro and native library, and with what its
files show (contents.py). It says for each selection what keeps it out of this project today.

Nothing is compiled. The source files in WORK are empty, and the real ones are only read. Cargo may not use
the network. A package that is missing in its local store is an error, not a gap. Cargo reports a feature
that is asked for on one platform for all of them, so a graph can be larger than the build, never smaller.

This is an inventory, not a review. It says what a package would bring along, not whether that is safe.
"""
import datetime
import json
import os
import pathlib
import re
import subprocess
import sys
import tomllib
from concurrent.futures import ThreadPoolExecutor

import contents

TARGETS = ["aarch64-apple-darwin", "x86_64-unknown-linux-gnu"]
POLICY = pathlib.Path(__file__).resolve().parents[2] / "registry/dependency_policy.json"

DEFAULT = None

# What plan section 5 wants to use, and what for. The third column names the features that are asked for.
# DEFAULT stands for what somebody gets who asks for nothing in particular.
SELECTIONS = [
    ("asupersync", "asupersync", ["host-supplied-runtime"], "scheduler, cancellation, obligations and time; the host supplies threads, clock and input"),
    ("asupersync", "asupersync", ["slim-runtime-profile"], "the same with threads, sockets and files of its own"),
    ("asupersync", "asupersync", DEFAULT, "the whole runtime with its network protocols and transfer"),
    ("asupersync", "franken-kernel", [], "shared vocabulary of the decision kernel"),
    ("asupersync", "franken-evidence", [], "shared vocabulary of evidence"),
    ("asupersync", "franken-decision", [], "shared vocabulary of decisions"),
    ("frankensqlite", "fsqlite", [], "control store"),
    ("frankensqlite", "fsqlite-mvcc", [], "witnesses and logical versions"),
    ("frankenfs", "ffs-repair", [], "coded repair of stored evidence"),
    ("frankenfs", "ffs-mvcc", [], "shared version bytes"),
    ("frankensearch", "frankensearch-core", [], "identities of search results"),
    ("frankensearch", "frankensearch-index", [], "search without a model loader"),
    ("franken_markdown", "franken_markdown", [], "source spans and bounded diffs"),
    ("franken_markdown", "franken_markdown", DEFAULT, "the same with its command line"),
    ("frankengraphdb", "fgdb-types", [], "typed references and control stream"),
    ("frankengraphdb", "fgdb", [], "temporal graph store"),
    ("franken_networkx", "fnx-classes", [], "graph views"),
    ("franken_networkx", "fnx-algorithms", [], "dominators and cuts"),
    ("franken_numpy", "fnp-ndarray", [], "shape and stride rules"),
    ("franken_numpy", "fnp-linalg", [], "QR and SVD for the codec"),
    ("frankentorch", "frankentorch-api", [], "native model, tap and gradients"),
    ("frankentorch", "frankentorch-kernel-cpu", [], "numerical kernels"),
]

# Plan section 2.1: Asupersync is the only runtime. Rayon starts threads of its own.
EXECUTORS = {"async-executor", "async-global-executor", "async-std", "rayon", "rayon-core", "smol", "tokio"}
# Libraries of systems that this project isn't built for. Code for them is never linked here.
ELSEWHERE = {
    "advapi32", "bcrypt", "bcryptprimitives", "kernel32", "ole32", "oleaut32", "time_service_ndk", "zircon",
}


def run(*command, **more):
    done = subprocess.run(command, capture_output=True, text=True, timeout=120, **more)
    if done.returncode:
        raise SystemExit(f"{' '.join(map(str, command))}\n{done.stderr.strip()[-1500:]}")
    return done.stdout


def export(repositories, work, name, earlier):
    """The manifests of one revision, with empty source files."""
    git = ["git", "-C", str(repositories / name)]
    address = run(*git, "remote", "get-url", "origin").strip().removesuffix(".git")
    revision = earlier.get(address.removeprefix("https://github.com/"), "refs/remotes/origin/main")
    revision = run(*git, "rev-parse", "--verify", revision + "^{commit}").strip()
    root = work / name
    files = run(*git, "ls-tree", "-r", "-z", "--name-only", revision).split("\0")
    manifests = [file for file in files if file.rsplit("/", 1)[-1] in ("Cargo.toml", "Cargo.lock")]
    for file in files:
        if file.endswith(".rs") or file in manifests:
            path = root / file
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_text("")
    for file in manifests:
        (root / file).write_text(run(*git, "show", f"{revision}:{file}"))
    return {
        "address": address, "revision": revision, "root": root, "manifests": manifests,
        "git": git, "files": files,
    }


def find(repository, package):
    for file in repository["manifests"]:
        if file.endswith("Cargo.toml"):
            manifest = tomllib.loads((repository["root"] / file).read_text())
            if manifest.get("package", {}).get("name") == package:
                return (repository["root"] / file).parent
    raise SystemExit(f"{repository['address']} has no package {package}")


def patches(repository):
    """The replacements that the repository itself builds with, at the same places."""
    table = tomllib.loads((repository["root"] / "Cargo.toml").read_text()).get("patch", {})
    lines = []
    for source, packages in table.items():
        lines.append(f"[patch.{json.dumps(source)}]")
        for name, entry in packages.items():
            if "path" in entry:
                entry = {**entry, "path": str((repository["root"] / entry["path"]).resolve())}
            inner = ", ".join(f"{json.dumps(key)} = {json.dumps(value)}" for key, value in entry.items())
            lines.append(f"{json.dumps(name)} = {{ {inner} }}")
    return "\n".join(lines)


def without_other_packages(files):
    """A package inside the folder of another one is a package of its own."""
    inner = [file.removesuffix("Cargo.toml") for file in files if file.endswith("/Cargo.toml")]
    return [file for file in files if not file.startswith(tuple(inner))]


def from_git(repository, folder):
    """The files of a package in the revision that was exported, and a way to read them."""
    place = folder.relative_to(repository["root"]).as_posix()
    start = "" if place == "." else place + "/"
    files = [file.removeprefix(start) for file in repository["files"] if file and file.startswith(start)]
    files = without_other_packages(files)
    wanted = [file for file in files if file.endswith(".rs")]
    asked = "".join(f"{repository['revision']}:{start}{file}\n" for file in wanted).encode()
    answer = subprocess.run(
        [*repository["git"], "cat-file", "--batch"], input=asked, capture_output=True, timeout=300, check=True
    ).stdout
    texts, at = {}, 0
    for file in wanted:
        line = answer.index(b"\n", at)
        size = int(answer[at:line].rsplit(b" ", 1)[1])
        texts[file] = answer[line + 1:line + 1 + size].decode(errors="replace")
        at = line + size + 2
    return files, texts.__getitem__


def from_store(folder):
    files = [
        path.relative_to(folder).as_posix() for path in folder.rglob("*")
        if path.is_file() and ".git" not in path.parts
    ]
    return without_other_packages(files), lambda file: (folder / file).read_text(errors="replace")


def look(manifest_path, repository):
    folder = manifest_path.parent
    files, read = from_git(repository, folder) if repository else from_store(folder)
    return contents.facts(files, read, tomllib.loads(manifest_path.read_text()))


def closure(work, repositories, selection, target):
    repository_name, package, features, _ = selection
    repository = repositories[repository_name]
    folder = find(repository, package)
    probe = work / "probe" / f"{package}-{'default' if features is DEFAULT else '-'.join(['only', *features])}-{target}"
    (probe / "src").mkdir(parents=True, exist_ok=True)
    (probe / "src/lib.rs").write_text("")
    (probe / "Cargo.toml").write_text(
        '[package]\nname = "closure-probe"\nversion = "0.0.0"\nedition = "2024"\n\n[workspace]\n\n'
        f"[dependencies]\n{json.dumps(package)} = {{ path = {json.dumps(str(folder))}, "
        f"default-features = {json.dumps(features is DEFAULT)}, features = {json.dumps(features or [])} }}\n\n"
        f"{patches(repository)}\n"
    )
    lock = repository["root"] / "Cargo.lock"
    (probe / "Cargo.lock").write_text(lock.read_text())
    text = run(
        "cargo", "metadata", "--format-version", "1", "--offline", "--filter-platform", target,
        "--manifest-path", probe / "Cargo.toml", cwd=probe,
        env={**os.environ, "CARGO_TERM_COLOR": "never"},
    )
    metadata = json.loads(text)
    checksums = {
        (row["name"], row["version"], row.get("source")): row.get("checksum")
        for row in tomllib.loads((probe / "Cargo.lock").read_text())["package"]
    }
    packages = {row["id"]: row for row in metadata["packages"]}
    nodes = {row["id"]: row for row in metadata["resolve"]["nodes"]}
    root = metadata["resolve"]["root"]
    waiting, seen = [root], set()
    while waiting:
        node = nodes[waiting.pop()]
        for edge in node["deps"]:
            kinds = {kind["kind"] for kind in edge["dep_kinds"]}
            if kinds - {"dev"} and edge["pkg"] not in seen:
                seen.add(edge["pkg"])
                waiting.append(edge["pkg"])
    found = []
    for identity in sorted(seen):
        row = packages[identity]
        kinds = {kind for part in row["targets"] for kind in part["kind"]}
        path = pathlib.Path(row["manifest_path"])
        source, owner = row["source"], None
        if source is None:
            owner = repositories[path.relative_to(work).parts[0]]
            source = f"git+{owner['address']}#{owner['revision']}"
        found.append({
            "name": row["name"],
            "version": row["version"],
            "source": source,
            "checksum": checksums.get((row["name"], row["version"], row["source"])),
            "features": sorted(nodes[identity]["features"]),
            "build_script": "custom-build" in kinds,
            "proc_macro": "proc-macro" in kinds,
            "native_library": row["links"],
            "at": (path, owner),
        })
    return found


def foreign(row, target):
    """Whether more than Rust comes along: other languages, libraries, or the system's own functions and calls."""
    links = [
        name for name in row["links"]
        if name not in ELSEWHERE and (target.endswith("-apple-darwin") or not name.startswith("framework:"))
    ]
    return bool(
        row["name"] == "libc" or row["name"].endswith("-sys") or links
        # rayon-core says `links` only so that a build holds it once.
        or (row["native_library"] and row["name"] not in EXECUTORS)
        # Cargo itself compiles and links only Rust. Everything else needs a build script.
        or (row["build_script"] and (row["other_languages"] or row["build_tools"] or row["compiled_files"]))
    )


def obstacles(packages, approved, target):
    """Every name that somebody has to answer for before this selection may come in."""
    outside = [row for row in packages if row["source"].startswith("registry+")]
    named = {
        "second_executor": [row for row in packages if row["name"] in EXECUTORS],
        "foreign_code": [row for row in packages if foreign(row, target)],
        "build_script": [row for row in packages if row["build_script"]],
        "proc_macro": [row for row in packages if row["proc_macro"]],
        "outside_without_approval": [
            row for row in outside if (row["name"], row["version"]) not in approved
        ],
    }
    return {kind: sorted({row["name"] for row in rows}) for kind, rows in named.items()}


def main():
    if len(sys.argv) not in (4, 5):
        raise SystemExit(__doc__)
    checkouts, work, out = (pathlib.Path(value).resolve() for value in sys.argv[1:4])
    earlier = json.loads(pathlib.Path(sys.argv[4]).read_text())["repositories"] if len(sys.argv) == 5 else {}
    work.mkdir(parents=True, exist_ok=True)
    if any(work.iterdir()):
        raise SystemExit(f"{work} is not empty")
    policy = json.loads(POLICY.read_text())
    approved = {(row["name"], row["version"]) for row in policy["admission"]["external_rows"]}
    names = sorted({name for name, *_ in SELECTIONS})
    with ThreadPoolExecutor(4) as pool:
        repositories = dict(zip(names, pool.map(lambda name: export(checkouts, work, name, earlier), names)))
        wanted = [(selection, target) for selection in SELECTIONS for target in TARGETS]
        closures = list(pool.map(lambda one: closure(work, repositories, *one), wanted))
        places = {row["at"][0]: row["at"][1] for found in closures for row in found}
        shown = dict(zip(places, pool.map(lambda place: look(*place), places.items())))
    for found in closures:
        for row in found:
            row.update(shown[row.pop("at")[0]])
    table, rows = {}, []
    for ((name, package, features, wanted_for), target), found in zip(wanted, closures):
        members = {}
        for row in found:
            # The same name and version may come from crates.io and from several revisions.
            place = "" if row["source"].startswith("registry+") else f" at {row['source'].split('#')[-1][:9]}"
            key = f"{row['name']} {row['version']}{place}"
            row = {"id": key, **row}
            members[key] = row.pop("features")
            if table.setdefault(key, row) != row:
                raise SystemExit(f"two different packages are called {key}")
        rows.append({
            "package": package,
            "repository": repositories[name]["address"].removeprefix("https://github.com/"),
            "features": "default" if features is DEFAULT else features,
            "target": target,
            "wanted_for": wanted_for,
            "owner": "systems",
            "decision": "not_admitted",
            "in_the_way": obstacles(found, approved, target),
            "closure": members,
        })
    result = {
        "schema": "fa.foundation-closures/2",
        "collected_on": datetime.date.today().isoformat(),
        "collected_by": "tools/foundation_closures/collect.py",
        "cargo": run("cargo", "--version").strip(),
        "repositories": {
            row["address"].removeprefix("https://github.com/"): row["revision"]
            for row in repositories.values()
        },
        "selections": rows,
        "packages": [table[key] for key in sorted(table)],
    }
    out.write_text(json.dumps(result, separators=(",", ":")).replace('{"package":', '\n{"package":')
                   .replace('{"id":', '\n{"id":') + "\n")
    for row in rows:
        features = row["features"] if isinstance(row["features"], str) else ",".join(row["features"]) or "none"
        counts = "  ".join(f"{len(names):3}" for names in row["in_the_way"].values())
        print(f"{row['package']:24} {features:22} {row['target'][:7]} {len(row['closure']):4}  {counts}")
    print("columns: packages, second executor, foreign code, build script, macro, outside without approval")


if __name__ == "__main__":
    main()
