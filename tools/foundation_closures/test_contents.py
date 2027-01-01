#!/usr/bin/env python3
"""contents.py finds what a package brings besides Rust, and does not count what only tests compile."""
import unittest

import contents


def facts(files, manifest=None):
    return contents.facts(list(files), files.__getitem__, manifest or {"package": {"name": "p"}})


class Contents(unittest.TestCase):
    def test_c_that_a_build_script_compiles(self):
        found = facts(
            {
                "src/lib.rs": "#![forbid(unsafe_code)]\n",
                "build.rs": "fn main() { cc::Build::new().file(\"c/a.c\").compile(\"a\"); }",
                "c/a.c": "", "c/a_avx2_unix.S": "", "c/a.h": "",
            },
            {"package": {"name": "p"}, "build-dependencies": {"cc": "1", "version_check": "0.9"}},
        )
        self.assertEqual(found["other_languages"], ["C", "assembly"])
        self.assertEqual(found["build_tools"], ["cc"])
        self.assertTrue(found["forbids_unsafe"])

    def test_a_tool_under_another_name_or_for_one_platform(self):
        manifest = {
            "package": {"name": "p"},
            "target": {"cfg(unix)": {"build-dependencies": {"compiler": {"package": "cc", "version": "1"}}}},
        }
        self.assertEqual(facts({"src/lib.rs": ""}, manifest)["build_tools"], ["cc"])

    def test_libraries_named_in_the_code_and_by_the_script(self):
        found = facts({
            "src/lib.rs": '#[link(name = "IOKit", kind = "framework")]\nextern "C" {}\n'
                          '#[cfg_attr(unix, link(name = "objc", kind = "dylib"))]\nextern "C" {}\n'
                          '// #[link(name = "comment")]\n',
            "build.rs": 'fn main() { println!("cargo:rustc-link-lib=z"); }',
        })
        self.assertEqual(found["links"], ["framework:IOKit", "objc", "z"])

    def test_what_the_code_can_reach(self):
        for source, expected in [
            ("fn f() { std::process::Command::new(p); }", ["programs"]),
            ("use std::process::{Child, Command};", ["programs"]),
            ("fn f() { std::net::TcpStream::connect(a); }", ["internet"]),
            ("fn f() { std::fs::read_to_string(p); }", ["files"]),
            ("fn f() { std::env::var_os(\"HOME\"); }", ["environment"]),
            # An ordinary name, a comment and a text are none of these.
            ("fn f(r: &Rng) { r.fork(); clap::Command::new(p); std::process::id(); }", []),
            ("// process::Command\nconst A: &str = \"TcpStream\"; const B: &str = r#\"fs::read\"#;", []),
        ]:
            self.assertEqual(facts({"src/lib.rs": source})["code_for"], expected, source)

    def test_only_what_a_build_without_tests_holds(self):
        start = "fn f() { std::process::Command::new(p); }"
        for files in [
            {"src/lib.rs": "#[cfg(test)]\nmod tests { fn g() { if a { } } " + start + " }"},
            {"src/lib.rs": "#[cfg(all(test, unix))]\n#[allow(dead_code)]\npub(crate) mod oracle;", "src/oracle.rs": start},
            {"src/lib.rs": "mod a;", "src/a.rs": "#[cfg(test)] mod t;", "src/a/t.rs": start},
            {"src/lib.rs": "", "tests/a.rs": start, "examples/b.rs": start, "src/a_tests.rs": start},
        ]:
            self.assertEqual(facts(files)["code_for"], [], files)
        # The code after it counts again, and so does code for every build but one with tests.
        for source in ["#[cfg(test)]\nmod tests { fn g() {} }\n" + start, "#[cfg(not(test))]\n" + start]:
            self.assertEqual(facts({"src/lib.rs": source})["code_for"], ["programs"], source)

    def test_the_build_script_is_looked_at_by_itself(self):
        files = {"src/lib.rs": "", "make.rs": "fn main() { std::process::Command::new(\"rustc\"); }"}
        found = facts(files, {"package": {"name": "p", "build": "make.rs"}})
        self.assertEqual((found["code_for"], found["build_script_code_for"]), ([], ["programs"]))

    def test_machine_code_that_was_compiled_before(self):
        found = facts({"src/lib.rs": "", "lib/linux/libx.a": "", "web/x.wasm": ""})
        self.assertEqual(found["compiled_files"], ["lib/linux/libx.a"])


if __name__ == "__main__":
    unittest.main()
