//! Invented owners in memory, every small tree against a search over real moves,
//! and the kernel of the machine the tests run on.
use super::*;
use std::collections::BTreeMap;

const GATE: u32 = 100;
const GATE_GROUP: u32 = 50;
const ACTOR: u32 = 200;
const ACTOR_GROUP: u32 = 60;

#[derive(Clone, Default)]
struct Tree {
    entries: BTreeMap<PathBuf, Entry>,
    /// Listed in its folder and gone when somebody looks.
    ghosts: Vec<PathBuf>,
}

impl Tree {
    fn new() -> Self {
        Self::default().folder("/", 0, 0, 0o755)
    }

    fn put(mut self, path: &str, kind: Kind, uid: u32, gid: u32, mode: u32) -> Self {
        let entry = Entry {
            kind,
            uid,
            gid,
            mode,
        };
        self.entries.insert(PathBuf::from(path), entry);
        self
    }

    fn folder(self, path: &str, uid: u32, gid: u32, mode: u32) -> Self {
        self.put(path, Kind::Folder, uid, gid, mode)
    }

    fn file(self, path: &str, uid: u32, gid: u32, mode: u32) -> Self {
        self.put(path, Kind::Other, uid, gid, mode)
    }

    fn link(self, path: &str, target: &str) -> Self {
        self.put(
            path,
            Kind::Link(PathBuf::from(target)),
            GATE,
            GATE_GROUP,
            0o777,
        )
    }

    /// `/srv/gate/record` with the given bits; `/srv` belongs to the administrator.
    fn gate(srv: u32, gate: u32, record: u32) -> Self {
        Self::new()
            .folder("/srv", 0, 0, srv)
            .folder("/srv/gate", GATE, GATE_GROUP, gate)
            .file("/srv/gate/record", GATE, GATE_GROUP, record)
    }
}

impl Entries for Tree {
    fn look(&self, path: &Path) -> io::Result<Entry> {
        self.entries
            .get(path)
            .cloned()
            .ok_or_else(|| ErrorKind::NotFound.into())
    }

    fn names(&self, folder: &Path, most: usize) -> io::Result<Vec<OsString>> {
        Ok(self
            .entries
            .keys()
            .chain(&self.ghosts)
            .filter(|path| path.parent() == Some(folder))
            .filter_map(|path| path.file_name().map(OsStr::to_owned))
            .take(most + 1)
            .collect())
    }
}

fn actor(groups: Option<&[u32]>) -> Account {
    Account::new(
        ACTOR,
        ACTOR_GROUP,
        groups.map(|groups| groups.iter().copied().collect()),
    )
}

fn open(path: &str, by: By) -> Answer {
    Answer::Open(Way {
        path: PathBuf::from(path),
        by,
    })
}

fn record(tree: &Tree, account: &Account) -> (Answer, Answer) {
    let path = Path::new("/srv/gate/record");
    (
        change(tree, account, path).unwrap(),
        read(tree, account, path).unwrap(),
    )
}

#[test]
fn a_private_folder_is_closed_and_each_loosened_bit_is_named() {
    let alone = actor(Some(&[]));
    let file = "/srv/gate/record";
    for (srv, gate, bits, changed, seen) in [
        (0o755, 0o700, 0o600, Answer::Closed, Answer::Closed),
        // Bits of a file that nobody else can get to do not matter.
        (0o755, 0o700, 0o666, Answer::Closed, Answer::Closed),
        (0o755, 0o755, 0o644, Answer::Closed, open(file, By::Read)),
        (0o755, 0o711, 0o644, Answer::Closed, open(file, By::Read)),
        (0o755, 0o744, 0o644, Answer::Closed, Answer::Closed),
        (
            0o755,
            0o755,
            0o646,
            open(file, By::Write),
            open(file, By::Read),
        ),
        (
            0o755,
            0o757,
            0o600,
            open("/srv/gate", By::Replace),
            Answer::Closed,
        ),
        // Writing without entering replaces nothing.
        (0o755, 0o752, 0o600, Answer::Closed, Answer::Closed),
        // The private folder itself can be swapped for another one.
        (
            0o777,
            0o700,
            0o600,
            open("/srv", By::Replace),
            Answer::Closed,
        ),
        (0o1777, 0o700, 0o600, Answer::Closed, Answer::Closed),
        (0o1777, 0o1757, 0o600, Answer::Closed, Answer::Closed),
    ] {
        assert_eq!(
            record(&Tree::gate(srv, gate, bits), &alone),
            (changed, seen),
            "{srv:o} {gate:o} {bits:o}"
        );
    }
}

#[test]
fn an_owner_is_never_held_back_by_bits() {
    let alone = actor(Some(&[]));
    let path = Path::new("/srv/gate/record");
    let own_file = Tree::gate(0o755, 0o755, 0).file("/srv/gate/record", ACTOR, GATE_GROUP, 0);
    assert_eq!(
        record(&own_file, &alone),
        (
            open("/srv/gate/record", By::Owner),
            open("/srv/gate/record", By::Owner)
        )
    );
    // Its own file in a folder that it cannot enter is out of its reach.
    let shut = Tree::gate(0o755, 0o700, 0).file("/srv/gate/record", ACTOR, GATE_GROUP, 0);
    assert_eq!(record(&shut, &alone), (Answer::Closed, Answer::Closed));
    let own_folder = Tree::gate(0o755, 0, 0o600).folder("/srv/gate", ACTOR, GATE_GROUP, 0);
    assert_eq!(
        record(&own_folder, &alone),
        (open("/srv/gate", By::Owner), Answer::Closed)
    );
    // In a shared folder where each owner keeps its own, that is still so.
    let own_entry = Tree::gate(0o1777, 0, 0o600).folder("/srv/gate", ACTOR, GATE_GROUP, 0);
    assert_eq!(
        change(&own_entry, &alone, path).unwrap(),
        open("/srv", By::Replace)
    );
    let administrator = Account::new(0, 0, Some(BTreeSet::new()));
    let private = Tree::gate(0o755, 0o700, 0o600);
    assert_eq!(
        record(&private, &administrator),
        (
            open("/srv/gate/record", By::Administrator),
            open("/srv/gate/record", By::Administrator)
        )
    );
}

#[test]
fn an_unsaid_group_is_never_called_closed() {
    let shared = Tree::gate(0o755, 0o755, 0o660);
    let way = |by| Way {
        path: PathBuf::from("/srv/gate/record"),
        by,
    };
    let unsure = |by| Answer::Unknown {
        group: GATE_GROUP,
        way: way(by),
    };
    assert_eq!(
        record(&shared, &actor(None)),
        (unsure(By::Write), unsure(By::Read))
    );
    assert_eq!(
        record(&shared, &actor(Some(&[GATE_GROUP]))),
        (Answer::Open(way(By::Write)), Answer::Open(way(By::Read)))
    );
    assert_eq!(
        record(&shared, &actor(Some(&[7]))),
        (Answer::Closed, Answer::Closed)
    );
    // A member gets the group's bits even where everybody else may do more.
    let shunned = Tree::gate(0o755, 0o755, 0o606);
    assert_eq!(
        record(&shunned, &actor(Some(&[GATE_GROUP]))),
        (Answer::Closed, Answer::Closed)
    );
    assert_eq!(
        record(&shunned, &actor(Some(&[]))),
        (Answer::Open(way(By::Write)), Answer::Open(way(By::Read)))
    );
    assert_eq!(
        record(&shunned, &actor(None)),
        (unsure(By::Write), unsure(By::Read))
    );
    // A certain way in outweighs an uncertain one, wherever it stands.
    let both = Tree::gate(0o777, 0o755, 0o660);
    assert_eq!(record(&both, &actor(None)).0, open("/srv", By::Replace));
}

#[test]
fn links_are_followed_and_guarded_like_the_folders_they_stand_in() {
    let alone = actor(Some(&[]));
    let ask = |tree: &Tree, path: &str| change(tree, &alone, Path::new(path));
    let base = Tree::gate(0o755, 0o755, 0o600).folder("/opt", 0, 0, 0o755);
    let kept = base
        .clone()
        .link("/opt/record", "/srv/gate/record")
        .link("/opt/near", "../srv/gate/../gate/record");
    assert_eq!(ask(&kept, "/opt/record").unwrap(), Answer::Closed);
    assert_eq!(ask(&kept, "/opt/near").unwrap(), Answer::Closed);
    let swappable = kept.clone().folder("/opt", 0, 0, 0o777);
    for link in ["/opt/record", "/opt/near"] {
        assert_eq!(ask(&swappable, link).unwrap(), open("/opt", By::Replace));
    }
    let leads_out = base
        .clone()
        .folder("/scratch", 0, 0, 0o777)
        .file("/scratch/judge", GATE, GATE_GROUP, 0o755)
        .link("/srv/gate/judge", "/scratch/judge");
    assert_eq!(
        ask(&leads_out, "/srv/gate/judge").unwrap(),
        open("/scratch", By::Replace)
    );
    let circle = base.link("/opt/a", "/opt/b").link("/opt/b", "/opt/a");
    assert_eq!(
        ask(&circle, "/opt/a").unwrap_err().kind(),
        ErrorKind::InvalidInput
    );
}

#[test]
fn what_cannot_be_seen_is_an_error_and_not_an_answer() {
    let alone = actor(Some(&[]));
    let tree = Tree::gate(0o755, 0o700, 0o600);
    for (path, kind) in [
        ("/srv/gate/absent", ErrorKind::NotFound),
        ("srv/gate/record", ErrorKind::InvalidInput),
        ("", ErrorKind::InvalidInput),
    ] {
        let path = Path::new(path);
        assert_eq!(change(&tree, &alone, path).unwrap_err().kind(), kind);
        assert_eq!(read(&tree, &alone, path).unwrap_err().kind(), kind);
    }
    assert_eq!(
        change(&tree, &alone, Path::new("/")).unwrap(),
        Answer::Closed
    );
}

#[test]
fn a_folder_is_only_as_closed_as_what_lies_in_it() {
    let alone = actor(Some(&[]));
    let folder = Path::new("/srv/gate");
    let mut tree = Tree::gate(0o755, 0o755, 0o644);
    assert_eq!(
        change_inside(&tree, &alone, folder).unwrap(),
        Answer::Closed
    );
    // The service replaces its files while somebody looks.
    tree.ghosts.push(folder.join("record.new"));
    assert_eq!(
        change_inside(&tree, &alone, folder).unwrap(),
        Answer::Closed
    );
    let loose = tree
        .clone()
        .file("/srv/gate/result", GATE, GATE_GROUP, 0o666);
    assert_eq!(change(&loose, &alone, folder).unwrap(), Answer::Closed);
    assert_eq!(
        change_inside(&loose, &alone, folder).unwrap(),
        open("/srv/gate/result", By::Write)
    );
    // A link to nothing is there, and what it will lead to is not known.
    let dangling = tree.link("/srv/gate/later", "/srv/absent");
    assert_eq!(
        change_inside(&dangling, &alone, folder).unwrap_err().kind(),
        ErrorKind::NotFound
    );
}

/// `/`, a folder, a folder in it and a file in that one.
const CHAIN: [&str; 4] = ["/", "/a", "/a/b", "/a/b/file"];

/// Let the account make every move the system allows, again and again: open up
/// what it owns, then replace an entry or write the file. No shortcut for owners.
fn succeeds(chain: &[Entry; 4], uid: u32, gid: u32) -> bool {
    let mut chain = chain.clone();
    let may = |entry: &Entry, bits: u32| {
        let class = match (entry.uid == uid, entry.gid == gid) {
            (true, _) => entry.mode / 0o100,
            (false, true) => entry.mode / 0o10,
            (false, false) => entry.mode,
        };
        class & bits == bits
    };
    loop {
        let reached = |chain: &[Entry; 4], at: usize| chain[..at].iter().all(|e| may(e, SEARCH));
        let opened = (0..4)
            .find(|&at| chain[at].uid == uid && chain[at].mode != 0o777 && reached(&chain, at));
        if let Some(at) = opened {
            chain[at].mode = 0o777;
            continue;
        }
        let replaced = (0..3).any(|at| {
            let shared =
                chain[at].mode & 0o1000 == 0 || chain[at].uid == uid || chain[at + 1].uid == uid;
            shared && reached(&chain, at + 1) && may(&chain[at], WRITE)
        });
        return replaced || (reached(&chain, 3) && may(&chain[3], WRITE));
    }
}

#[test]
fn every_small_tree_agrees_with_trying_every_move() {
    let owners = [
        (GATE, GATE_GROUP),
        (GATE, ACTOR_GROUP),
        (ACTOR, GATE_GROUP),
        (ACTOR, ACTOR_GROUP),
    ];
    let folders: Vec<Entry> = [0, SEARCH, WRITE | SEARCH]
        .iter()
        .flat_map(|group| [0, SEARCH, WRITE | SEARCH].map(|other| group * 0o10 + other))
        .flat_map(|bits| [bits, bits | STICKY])
        .flat_map(|mode| {
            owners.map(|(uid, gid)| Entry {
                kind: Kind::Folder,
                uid,
                gid,
                mode,
            })
        })
        .collect();
    let files: Vec<Entry> = [0, WRITE, WRITE * 0o10, WRITE * 0o11]
        .into_iter()
        .flat_map(|mode| {
            owners.map(|(uid, gid)| Entry {
                kind: Kind::Other,
                uid,
                gid,
                mode,
            })
        })
        .collect();
    let target = Path::new(CHAIN[3]);
    let root = Tree::new().entries.remove(Path::new("/")).unwrap();
    let mut seen = [0_u32; 2];
    for a in &folders {
        for b in &folders {
            for file in &files {
                let chain = [root.clone(), a.clone(), b.clone(), file.clone()];
                let tree = Tree {
                    entries: CHAIN
                        .iter()
                        .map(PathBuf::from)
                        .zip(chain.iter().cloned())
                        .collect(),
                    ghosts: Vec::new(),
                };
                let expected = succeeds(&chain, ACTOR, ACTOR_GROUP);
                let answer = change(&tree, &actor(Some(&[])), target).unwrap();
                assert_eq!(!answer.is_closed(), expected, "{chain:?} {answer:?}");
                seen[usize::from(expected)] += 1;
                // Without word about its groups the answer covers both cases.
                let member = change(&tree, &actor(Some(&[GATE_GROUP])), target).unwrap();
                match change(&tree, &actor(None), target).unwrap() {
                    Answer::Closed => assert!(answer.is_closed() && member.is_closed()),
                    Answer::Open(_) => assert!(!answer.is_closed() && !member.is_closed()),
                    Answer::Unknown { group, .. } => assert_eq!(group, GATE_GROUP),
                }
            }
        }
    }
    assert!(seen[0] > 1000 && seen[1] > 1000, "{seen:?}");
}

#[cfg(unix)]
mod disk {
    use super::*;
    use std::fs::{self, File, OpenOptions, Permissions};
    use std::os::unix::fs::PermissionsExt;

    struct Place(PathBuf);

    impl Place {
        fn new(name: &str) -> Self {
            // A build machine's own temporary folder may stand in loose ones.
            let path = Path::new("/tmp")
                .canonicalize()
                .unwrap()
                .join(format!("fa-reach-{name}-{}", std::process::id()));
            fs::create_dir(&path).unwrap();
            Self(path)
        }
    }

    impl Drop for Place {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn set(path: &Path, mode: u32) {
        fs::set_permissions(path, Permissions::from_mode(mode)).unwrap();
    }

    #[test]
    fn the_kernel_agrees_about_every_mode_of_an_own_file_and_folder() {
        let place = Place::new("modes");
        let (file, folder) = (place.0.join("file"), place.0.join("folder"));
        fs::write(&file, "x").unwrap();
        fs::create_dir(&folder).unwrap();
        fs::write(folder.join("inside"), "y").unwrap();
        let owner = Disk.look(&file).unwrap();
        let account = Account::new(owner.uid, owner.gid, Some(BTreeSet::new()));
        let says =
            |entry: &Entry, bits| account.uid == 0 || account.granted(entry, bits) == Grant::Yes;
        for mode in 0..0o1000 {
            set(&file, mode);
            let entry = Disk.look(&file).unwrap();
            assert_eq!(entry.mode, mode);
            assert_eq!(says(&entry, READ), File::open(&file).is_ok(), "{mode:o}");
            let written = OpenOptions::new().append(true).open(&file).is_ok();
            assert_eq!(says(&entry, WRITE), written, "{mode:o}");

            set(&folder, mode);
            let entry = Disk.look(&folder).unwrap();
            let entered = fs::symlink_metadata(folder.join("inside")).is_ok();
            assert_eq!(says(&entry, SEARCH), entered, "{mode:o}");
            assert_eq!(
                says(&entry, READ),
                fs::read_dir(&folder).is_ok(),
                "{mode:o}"
            );
            let added = File::create_new(folder.join("new")).is_ok();
            assert_eq!(says(&entry, WRITE | SEARCH), added, "{mode:o}");
            if added {
                fs::remove_file(folder.join("new")).unwrap();
            }
        }
        set(&folder, 0o700);
    }

    /// Files of other owners, and this process's own account as the actor.
    #[cfg(target_os = "linux")]
    #[test]
    fn what_is_called_closed_for_this_account_the_kernel_refuses_to_open() {
        let status = fs::read_to_string("/proc/self/status").unwrap();
        let numbers = |name: &str| -> Vec<u32> {
            status
                .lines()
                .find_map(|line| line.strip_prefix(name))
                .unwrap()
                .split_whitespace()
                .map(|number| number.parse().unwrap())
                .collect()
        };
        // Real, effective, saved, file system: the second one is asked here.
        let account = Account::new(
            numbers("Uid:")[1],
            numbers("Gid:")[1],
            Some(numbers("Groups:").into_iter().collect()),
        );
        let mut opened = 0;
        for name in Disk.names(Path::new("/etc"), MAX_ENTRIES).unwrap() {
            let path = Path::new("/etc").join(name);
            if !fs::metadata(&path).is_ok_and(|metadata| metadata.is_file()) {
                continue;
            }
            let answer = read(&Disk, &account, &path).unwrap();
            let real = File::open(&path).is_ok();
            assert!(!(answer.is_closed() && real), "{path:?}: {answer:?}");
            opened += u32::from(real);
        }
        assert!(opened > 0, "no file of /etc could be read");
        assert!(
            read(&Disk, &account, Path::new("/etc/passwd")).is_ok_and(|answer| !answer.is_closed())
        );
    }

    #[test]
    fn another_account_is_kept_out_of_a_private_folder_on_this_disk() {
        let place = Place::new("other");
        let record = place.0.join("record");
        fs::write(&record, "kept").unwrap();
        set(&record, 0o644);
        let own = Disk.look(&record).unwrap();
        let other = Account::new(
            own.uid.wrapping_add(7).max(1),
            own.gid.wrapping_add(7).max(1),
            Some(BTreeSet::new()),
        );
        set(&place.0, 0o755);
        assert_eq!(change(&Disk, &other, &record).unwrap(), Answer::Closed);
        assert_eq!(
            read(&Disk, &other, &record).unwrap(),
            Answer::Open(Way {
                path: record.clone(),
                by: By::Read
            })
        );
        set(&place.0, 0o700);
        assert_eq!(read(&Disk, &other, &record).unwrap(), Answer::Closed);
        set(&place.0, 0o777);
        assert_eq!(
            change(&Disk, &other, &record).unwrap(),
            Answer::Open(Way {
                path: place.0.clone(),
                by: By::Replace
            })
        );
        let owner = Account::new(own.uid, own.gid, Some(BTreeSet::new()));
        set(&place.0, 0o700);
        assert!(!change(&Disk, &owner, &record).unwrap().is_closed());
    }
}
