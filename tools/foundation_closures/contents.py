"""What the files of one package show: other languages, libraries, and words for what it can reach.

Cargo's metadata says only that a package has a build script. It doesn't say that the script compiles C,
which framework the code links on a Mac, or whether there is code for the internet. That is read here from
the files. A word counts wherever it stands outside tests, examples and comments, also in code that the
chosen features or the platform leave out. So this names more than a build would hold, not less.
"""
import re

LANGUAGES = {
    "asm": "assembly", "c": "C", "cc": "C++", "cpp": "C++", "cu": "CUDA", "cxx": "C++", "f": "Fortran",
    "f90": "Fortran", "go": "Go", "m": "Objective-C", "metal": "Metal", "mm": "Objective-C", "s": "assembly",
    "swift": "Swift",
}
# Machine code that somebody compiled before. No linker for Linux or a Mac takes a .wasm file.
COMPILED = {"a", "dll", "dylib", "exe", "lib", "node", "o", "obj", "so"}
# Tools with which a build script compiles other languages or looks for their libraries.
TOOLS = {"autotools", "bindgen", "cc", "cmake", "nasm-rs", "pkg-config", "system-deps", "vcpkg"}
ASIDE = re.compile(r"(^|/)(tests?|testdata|benches|bench|benchmarks|examples?|fuzz|ci|docs?)/|(^|/)(\w+_)?tests?\.rs$")

# Comments, texts and characters. What is left is code.
SILENT = re.compile(
    r"//[^\n]*|/\*.*?\*/|\bb?r(#*)\".*?\"\1|\bb?\"(?:\\.|[^\"\\])*\"|\"(?:\\.|[^\"\\])*\"|'(?:\\[^']+|[^\\'])'",
    re.S,
)
COMMENT = re.compile(r"//[^\n]*|/\*.*?\*/", re.S)
# What only a build with tests compiles, as far as the `{` or `;` of the item.
ONLY_TESTS = re.compile(
    r"#\s*\[\s*cfg\s*\(\s*(?:all\s*\(\s*)?test\b[^\]]*\]\s*(?:#\s*\[[^\]]*\]\s*)*"
    r"(?:pub\s*(?:\([^)]*\))?\s*)?(mod|fn|impl)\b\s*(\w*)[^{;]*([{;])"
)
WORDS = {
    "environment": re.compile(r"\benv\s*::\s*(?:\{[^{}]*\bvars?\b|vars?(?:_os)?\b)"),
    "files": re.compile(
        r"\bFile\s*::\s*(?:create|create_new|open|options)\b|\bOpenOptions\s*::\s*new\b"
        r"|\bfs\s*::\s*(?:copy|create_dir|hard_link|read|remove|rename|set_permissions|write)\w*"
    ),
    "internet": re.compile(
        r"\b(?:TcpListener|TcpSocket|TcpStream|ToSocketAddrs|UdpSocket|sockaddr_in6?|to_socket_addrs)\b"
    ),
    "programs": re.compile(
        r"\bprocess\s*::\s*(?:Command\b|\{[^{}]*\bCommand\b)|\b(?:execve|execveat|posix_spawnp?|vfork)\s*\("
    ),
}


def ending(file):
    name = file.rsplit("/", 1)[-1]
    return name.rsplit(".", 1)[-1].lower() if "." in name else ""


def without_tests(code):
    """`code` has no comments and texts. Also gives the modules that lie in files for tests only."""
    kept, modules, at = [], set(), 0
    while found := ONLY_TESTS.search(code, at):
        kept.append(code[at:found.start()])
        at = found.end()
        if found[3] == "{":
            depth = 1
            while depth and at < len(code):
                depth += {"{": 1, "}": -1}.get(code[at], 0)
                at += 1
        elif found[1] == "mod":
            modules.add(found[2])
    return "".join([*kept, code[at:]]), modules


def reaches(texts):
    """What the code outside tests has words for. `texts` has the content of every Rust file by its path."""
    code, aside = {}, set()
    for file, text in texts.items():
        code[file], modules = without_tests(SILENT.sub(" ", text))
        folder, _, name = file.rpartition("/")
        inner = folder if name in ("lib.rs", "main.rs", "mod.rs") else file.removesuffix(".rs")
        aside |= {f"{inner}/{module}".lstrip("/") for module in modules}
    left = [
        text for file, text in code.items()
        if not any(file == f"{place}.rs" or file.startswith(f"{place}/") for place in aside)
    ]
    return sorted(name for name, word in WORDS.items() if any(word.search(text) for text in left))


def links(rust, scripts):
    """The libraries that the code names, and those that the build script hands to the linker."""
    found = set()
    for text in rust:
        for inner in re.findall(r"\blink\s*\(([^()]*\bname\s*=[^()]*)\)", COMMENT.sub(" ", text)):
            name = re.search(r'\bname\s*=\s*"([^"]+)"', inner)
            kind = re.search(r'\bkind\s*=\s*"framework"', inner)
            found.add(("framework:" if kind else "") + (name[1] if name else "?"))
    for text in scripts:
        for name in re.findall(r"rustc-link-lib=([^\"\\\s]*)", COMMENT.sub(" ", text)):
            found.add(name or "?")
    return sorted(found)


def facts(files, read, manifest):
    """`files` are the package's own, seen from its folder. `read` gives the text of one."""
    shipped = [file for file in files if not ASIDE.search(file)]
    named = manifest.get("package", {}).get("build")
    first = (named if isinstance(named, str) else "build.rs").removeprefix("./")
    script = {file for file in shipped if file == first or (file.startswith("build/") and file.endswith(".rs"))}
    if named is False:
        script = set()
    rust = {file: read(file) for file in shipped if file.endswith(".rs")}
    scripts = {file: rust.pop(file) for file in sorted(script) if file in rust}
    tools = {
        entry.get("package", name) if isinstance(entry, dict) else name
        for table in [manifest, *manifest.get("target", {}).values()]
        for name, entry in table.get("build-dependencies", {}).items()
    }
    roots = [rust[file] for file in ("src/lib.rs", "lib.rs") if file in rust]
    return {
        "forbids_unsafe": any(re.search(r"^\s*#!\[forbid\([^)]*\bunsafe_code\b", text, re.M) for text in roots),
        "other_languages": sorted({LANGUAGES[ending(file)] for file in shipped if ending(file) in LANGUAGES}),
        "build_tools": sorted(tools & TOOLS),
        "links": links(rust.values(), scripts.values()),
        "compiled_files": sorted(file for file in files if ending(file) in COMPILED),
        "code_for": reaches(rust),
        "build_script_code_for": reaches(scripts),
    }
