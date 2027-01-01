import tempfile
import unittest
from pathlib import Path

import spread
from near import known


class Spread(unittest.TestCase):
    def setUp(self):
        self.folder = tempfile.TemporaryDirectory()
        self.addCleanup(self.folder.cleanup)
        self.root = Path(self.folder.name)
        for name, text in {
            "tests/cli.rs": '#[test]\nfn a_clip_slows() {}\n#[cfg(target_os = "macos")]\n#[test]\nfn a_clip_on_a_mac() {}\n#[test]\nfn a_door_shuts() {}\n',
            "src/main.rs": "mod chip;\n",
            "src/chip.rs": '#[cfg(not(all(target_os = "macos", target_arch = "aarch64")))]\nmod none {}\n#[cfg(all(target_os = "macos", target_arch = "aarch64"))]\n#[path = "metal.rs"]\nmod metal;\n#[test]\nfn a_clip_is_drawn() {}\n',
            "src/metal.rs": "#[test]\nfn a_clip_in_strips() {}\n",
        }.items():
            file = self.root / name
            file.parent.mkdir(exist_ok=True)
            file.write_text(text)

    def test_what_exists_only_on_a_mac_is_left_out_and_named(self):
        names, left = spread.chosen(["a_clip"], known(self.root), spread.elsewhere(self.root))
        self.assertEqual(names, ["a_clip_is_drawn", "a_clip_slows"])
        self.assertEqual(left, ["a_clip_in_strips", "a_clip_on_a_mac"])

    def test_every_test_is_in_exactly_one_part(self):
        names = [f"t{k}" for k in range(11)]
        parts = spread.parts(names, 4)
        self.assertEqual(len(parts), 4)
        self.assertEqual(sorted(sum(parts, [])), sorted(names))
        self.assertEqual(spread.parts(["a"], 3), [["a"]])


if __name__ == "__main__":
    unittest.main()
