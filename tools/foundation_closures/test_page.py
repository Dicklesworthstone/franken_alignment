#!/usr/bin/env python3
"""docs/FOUNDATION_CLOSURES.md says what registry/foundation_closures.json says."""
import json
import pathlib
import unittest

ROOT = pathlib.Path(__file__).resolve().parents[2]
LINUX = "x86_64-unknown-linux-gnu"
# How the page calls a selection that is more than a package without features.
NAMES = {
    "`asupersync`, core only": ("asupersync", "host-supplied-runtime"),
    "`asupersync`, with sockets and threads": ("asupersync", "slim-runtime-profile"),
    "`asupersync`, as it comes": ("asupersync", "default"),
}


def selections(target_is_linux):
    inventory = json.loads((ROOT / "registry/foundation_closures.json").read_text())
    found = {}
    for row in inventory["selections"]:
        if (row["target"] == LINUX) == target_is_linux:
            features = row["features"]
            features = features if isinstance(features, str) else ",".join(features)
            found[row["package"], features] = row
    return found


def expected(row):
    obstacles = row["in_the_way"]
    foreign = ", ".join(f"`{name}`" for name in obstacles["foreign_code"])
    return [
        str(len(row["closure"])),
        str(len(obstacles["outside_without_approval"])),
        str(len(obstacles["build_script"])),
        str(len(obstacles["proc_macro"])),
        "Rayon" if obstacles["second_executor"] else "no",
        foreign or "no",
    ]


class Page(unittest.TestCase):
    def setUp(self):
        self.page = (ROOT / "docs/FOUNDATION_CLOSURES.md").read_text()
        self.linux, self.mac = selections(True), selections(False)

    def test_the_table_is_complete_and_right(self):
        shown = {}
        for line in self.page.splitlines():
            cells = [cell.strip() for cell in line.strip("|").split("|")]
            if len(cells) == 8 and cells[2].isdigit():
                shown[NAMES.get(cells[0], (cells[0].strip("`"), ""))] = cells[2:]
        command_line = ("franken_markdown", "default")
        self.assertEqual(set(shown) | {command_line}, set(self.linux))
        for selection, cells in shown.items():
            self.assertEqual(cells, expected(self.linux[selection]), selection)
        row = expected(self.linux[command_line])
        self.assertIn(f"{row[0]} packages, {row[1]} from outside", self.page)

    def test_what_the_page_says_about_macs(self):
        differences = [
            abs(len(self.linux[key]["closure"]) - len(self.mac[key]["closure"])) for key in self.linux
        ]
        self.assertEqual(max(differences), 6)
        self.assertIn("differ by up to six", self.page)
        for row in self.mac.values():
            self.assertNotIn("linux-raw-sys", row["in_the_way"]["foreign_code"])

    def test_two_packages_bring_nothing_from_outside(self):
        clean = {
            key[0] for key, row in self.linux.items() if not any(row["in_the_way"].values())
        }
        self.assertEqual(clean, {"fnp-ndarray", "franken_markdown"})


if __name__ == "__main__":
    unittest.main()
