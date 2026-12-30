# What the foundations would bring along

FrankenAlignment is to grow on Asupersync and packages of the FrankenSuite. Before one of them comes in,
somebody has to answer for everything it brings: every package behind it, every script that runs during
the build, every line of foreign code. This page says how much that is today.

The numbers are from 2026-12-30. For each package that [the plan](../COMPREHENSIVE_PLAN_FOR_THE_DESIGN_OF_FRANKENALIGNMENT.md#5-foundation-audit-and-reuse-contracts)
wants to use, Cargo resolved the whole graph at the newest published revision, for Macs and for Linux, with
the smallest set of features that somebody could ask for. The full list, package by package with source,
checksum and features, is in [`registry/foundation_closures.json`](../registry/foundation_closures.json).

**Nothing here is admitted.** The build still holds nine packages from outside and none of these.

| Package | Wanted for | Packages in all | From crates.io, not approved | Build scripts | Macros | Second executor | Foreign code |
|---|---|---|---|---|---|---|---|
| `fnp-ndarray` | Shape and stride rules | 1 | 0 | 0 | 0 | no | no |
| `franken_markdown` | Source spans, bounded diffs | 3 | 0 | 0 | 0 | no | no |
| `asupersync`, core only | Scheduler, cancellation, obligations, time | 5 | 4 | 2 | 0 | no | no |
| `franken-kernel` | Vocabulary of decisions | 8 | 7 | 4 | 1 | no | no |
| `fnp-linalg` | QR and SVD | 9 | 6 | 5 | 0 | Rayon | `libc` |
| `franken-evidence` | Vocabulary of evidence | 12 | 11 | 6 | 1 | no | no |
| `asupersync`, with sockets and threads | The same with its own input and output | 13 | 10 | 4 | 0 | no | `libc`, `linux-raw-sys` |
| `franken-decision` | Vocabulary of decisions | 14 | 11 | 6 | 1 | no | no |
| `frankentorch-kernel-cpu` | Numerical kernels | 18 | 16 | 5 | 2 | no | no |
| `fnx-classes` | Graph views | 26 | 22 | 7 | 1 | no | no |
| `frankentorch-api` | Model, tap and gradients | 31 | 24 | 8 | 2 | Rayon | no |
| `fnx-algorithms` | Dominators and cuts | 45 | 38 | 12 | 1 | Rayon | no |
| `asupersync`, as it comes | Everything, with network protocols | 120 | 106 | 24 | 10 | no | `libc`, `linux-raw-sys` |
| `fgdb-types` | Typed references | 140 | 125 | 25 | 9 | no | `libc`, `linux-raw-sys` |
| `frankensearch-core` | Identities of search results | 153 | 139 | 26 | 11 | no | `libc`, `linux-raw-sys` |
| `frankensearch-index` | Search | 162 | 147 | 28 | 12 | no | `libc`, `linux-raw-sys` |
| `fsqlite-mvcc` | Witnesses and versions | 172 | 146 | 29 | 10 | no | `libc`, `linux-raw-sys` |
| `fgdb` | Graph store | 178 | 139 | 29 | 9 | Rayon | `libc`, `linux-raw-sys` |
| `ffs-repair` | Coded repair | 180 | 164 | 29 | 12 | Rayon | `libc`, `linux-raw-sys` |
| `fsqlite` | Control store | 181 | 149 | 30 | 10 | no | `libc`, `linux-raw-sys` |
| `ffs-mvcc` | Shared version bytes | 187 | 170 | 29 | 12 | Rayon | `libc`, `linux-raw-sys` |

The table shows Linux. On a Mac the numbers differ by up to six, and `linux-raw-sys` is absent. The file
also has `franken_markdown` with its command line: 20 packages, 17 from outside.

## What follows from it

**Two packages could come first.** `fnp-ndarray` and `franken_markdown` bring nothing from outside, run no
build script and need no foreign code. What is left for them is to read their own sources and to decide.

**Asupersync has a small core now.** In September its smallest build still needed the serialization,
cryptography and process packages, and that blocked everything built on it. Since then a feature,
`host-supplied-runtime`, leaves the scheduler, cancellation, obligations and time, and lets the host
supply threads, clock and input. It needs four packages: `memchr`, `portable-atomic`, `slab` and
`smallvec`. Two build scripts would have to be approved, its own, which asks Git for the revision and can
start the compiler, and that of `portable-atomic`. All four packages contain unsafe code, `portable-atomic`
the most, and so do parts of Asupersync itself. Nobody has read any of that for this project.

**The large numbers have one cause.** FrankenSQLite, FrankenSearch and FrankenGraphDB ask for Asupersync
without its default features. They still get everything, because they take version 0.7.0 of
2026-11-21, and the core was split off a month later. With today's Asupersync in its place, Cargo resolves:

| Package | Now | With today's Asupersync |
|---|---|---|
| `fsqlite` | 181 | 87 |
| `fsqlite-mvcc` | 172 | 72 |
| `frankensearch-core` | 153 | 47 |
| `ffs-repair`, which asks for the default features | 180 | 167 |

So a release of Asupersync would do more here than any work in this repository. Whether these packages
still compile with the small core was not tried.

**One build could hold two runtimes.** Some packages take Asupersync 0.7.0 from crates.io, FrankenGraphDB
takes the same version from Git. To Cargo these are different packages. Used together they would not share a
scheduler, and a cancelled region in one would mean nothing to the other.

**Rayon has to go or be switched off** in `fnp-linalg`, `frankentorch-api`, `fnx-algorithms`, FrankenFS and
`fgdb`. The project allows one executor.

## How to repeat it

```
python3 tools/foundation_closures/collect.py FOLDER_WITH_THE_REPOSITORIES NEW_EMPTY_FOLDER registry/foundation_closures.json
```

It takes about 40 seconds, compiles nothing and stays off the network. A package that Cargo has never
downloaded on the machine is an error. The revisions are those of `origin/main` as last fetched.

The official check compares the file with the policy. Every foundation that the policy names must be in it,
for both targets, with every fact about every package, an owner and a decision. What stands in the way it
works out itself. It can't collect the graphs again, because the repositories are not on the build machine.

## What this does not show

- That a package is safe, correct or even compiles. No source of a foundation was read for this page.
- What a build script or a macro does. The file says only that there is one.
- What the packages do while they run, such as fetching a model.
- The state of tomorrow. The file names its revisions, and these repositories change every day.
- That a graph is as small as it could be. Cargo reports a feature that one platform asks for on all of
  them, so a graph may be larger than the build. It is never smaller.
