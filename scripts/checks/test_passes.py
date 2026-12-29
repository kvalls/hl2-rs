"""A remembered pass counts only while every input of the check is unchanged."""
import contextlib
import io
import os
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

import changed
import passes
import replays

SCRIPT = '''"""Doc."""
from helper import look
LIMIT = 3
TABLE = {"one": 1, "two": 2}

def used():
    return LIMIT

def other():
    return 0

def check():
    """The check."""
    used()

def keyed(fixture):
    return TABLE[fixture], TABLE.get(fixture), fixture in TABLE

def whole(fixture):
    return len(TABLE), TABLE[fixture]

def pictures():
    look()
'''


class CodeIdentity(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.path = Path(folder.name) / "script.py"
        self.path.with_name("helper.py").write_text("def look(): pass\n", encoding="utf-8")

    def identity(self, root, fixture=None, table=None, **replace):
        text = SCRIPT
        for old, new in replace.get("edits", []):
            self.assertIn(old, text)
            text = text.replace(old, new)
        self.path.write_text(text, encoding="utf-8")
        return passes.Code(self.path).reach([root], fixture, {"TABLE": table or {"one": 1, "two": 2}})[0]

    def test_only_what_the_check_can_reach_counts(self):
        base = self.identity("check")
        for edit, same in ((("return LIMIT", "return LIMIT + 1"), False), (("LIMIT = 3", "LIMIT = 4"), False),
                           (("return 0", "return 1"), True), (("LIMIT = 3", "LIMIT = 3  # three"), True),
                           (("def other", "print('at import')\n\ndef other"), False),
                           (("def other", "if LIMIT:\n    LIMIT = 9\n\ndef other"), False)):
            with self.subTest(edit=edit):
                self.assertEqual(self.identity("check", edits=[edit]) == base, same)

    def test_a_helper_module_counts_for_who_uses_it(self):
        before = self.identity("pictures"), self.identity("check")
        self.path.with_name("helper.py").write_text("def look(): return 1\n", encoding="utf-8")
        self.assertNotEqual(self.identity("pictures"), before[0])
        self.assertEqual(self.identity("check"), before[1])

    def test_a_table_counts_with_the_entry_of_the_fixture_only_when_looked_up_by_it(self):
        changed_two = {"one": 1, "two": 9}
        edit = {"edits": [('"two": 2', '"two": 9')]}
        self.assertEqual(self.identity("keyed", "one"), self.identity("keyed", "one", changed_two, **edit))
        self.assertNotEqual(self.identity("keyed", "two"), self.identity("keyed", "two", changed_two, **edit))
        self.assertNotEqual(self.identity("whole", "one"), self.identity("whole", "one", changed_two, **edit))

    def test_every_replay_check_has_an_identity_that_does_not_change_between_reads(self):
        first, pictures = replays.code_of(replays.CHECKS)
        self.assertEqual(first, replays.code_of(replays.CHECKS)[0])
        self.assertEqual(set(first), {c.name for c in replays.CHECKS})
        self.assertIn("lamp_emission", pictures)
        self.assertNotIn("submenus", pictures)


class Remembering(unittest.TestCase):
    FILES = {"test-inputs/a.json": "1", "test-inputs/b.json": "2"}

    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.path = Path(folder.name) / "passes.json"

    def memory(self, shared="s", files=None):
        return passes.Passes(self.path, shared, files or self.FILES)

    def keep(self, ok=True, **state):
        memory = self.memory(**state)
        flaky = memory.add("check", "code", ok, ["test-inputs/a.json"], ["map"])
        memory.write()
        return flaky

    def test_each_input_invalidates_the_pass(self):
        self.keep()
        self.assertTrue(self.memory().passed("check", "code"))
        self.assertFalse(self.memory().passed("other", "code"))
        self.assertFalse(self.memory().passed("check", "new code"))
        self.assertFalse(self.memory(shared="new").passed("check", "code"))
        self.assertFalse(self.memory(files={**self.FILES, "test-inputs/a.json": "9"}).passed("check", "code"))
        self.assertFalse(self.memory(files={"test-inputs/b.json": "2"}).passed("check", "code"))
        self.assertTrue(self.memory(files={**self.FILES, "test-inputs/b.json": "9"}).passed("check", "code"))

    def test_an_earlier_state_finds_its_pass_again(self):
        self.keep()
        self.keep(shared="new")
        self.assertTrue(self.memory().passed("check", "code"))

    def test_a_failure_is_not_a_pass_and_both_together_are_flaky(self):
        self.assertFalse(self.keep(ok=False))
        self.assertFalse(self.memory().passed("check", "code"))
        self.assertTrue(self.keep(ok=True))
        self.assertFalse(self.memory().passed("check", "code"))
        self.assertTrue(self.keep(ok=True))

    def test_nothing_is_remembered_without_a_known_state(self):
        self.keep(shared=None)
        self.assertFalse(self.memory(shared=None).passed("check", "code"))

    def test_an_input_that_was_not_seen_is_never_the_same(self):
        memory = self.memory()
        memory.add("check", "code", True, ["cfg/local.cfg"], [])
        self.assertFalse(memory.passed("check", "code"))

    def test_a_folder_stands_for_its_file_names(self):
        names = passes.content(self.FILES, "test-inputs/")
        self.assertEqual(passes.content({**self.FILES, "test-inputs/a.json": "9"}, "test-inputs/"), names)
        self.assertNotEqual(passes.content({**self.FILES, "test-inputs/c.json": "3"}, "test-inputs/"), names)


class SharedState(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.root = Path(folder.name)
        (self.root / "assets").mkdir()
        (self.root / "game").write_text("one", encoding="utf-8")
        (self.root / "assets/a.wesl").write_text("one", encoding="utf-8")

    def state(self, files=None, installed="i", settings=None):
        return passes.shared_state(files or {}, self.root / "game", self.root / "assets", installed, settings or {})

    def test_package_installation_and_settings_count(self):
        base = self.state()
        self.assertEqual(self.state(), base)
        self.assertNotEqual(self.state(installed="j"), base)
        self.assertNotEqual(self.state(settings={"TIMESCALE": "1"}), base)
        self.assertIsNone(self.state(installed=None))
        for name in ("game", "assets/a.wesl"):
            before = self.state()
            (self.root / name).write_text("two", encoding="utf-8")
            self.assertNotEqual(self.state(), before, name)

    def test_unknown_files_count_and_unread_ones_do_not(self):
        base = self.state()
        for path in ("cfg/plan.json", "new-folder/data.bin", "test-inputs/objectives/a.json", "profiles/test.json"):
            self.assertNotEqual(self.state({path: "1"}), base, path)
        for path in ("MODLOG.md", "docs/a.json", "crates/hl2-ui/src/lib.rs", "test-inputs/a.json",
                     "test-inputs/expected/a.json", "test-inputs/routes/a.json", "test-inputs/expected/gaps/a.json",
                     "scripts/checks/replays.py", "Cargo.lock"):
            self.assertEqual(self.state({path: "1"}), base, path)

    def test_installed_files_count_by_size_and_time(self):
        self.assertIsNone(passes.installed_state([]))
        folder = self.root / "assets"
        before = passes.installed_state([folder])
        os.utime(folder / "a.wesl", (1, 1))
        self.assertNotEqual(passes.installed_state([folder]), before)


class Snapshot(unittest.TestCase):
    def test_uncommitted_and_new_files_are_in_it_and_the_index_stays(self):
        with tempfile.TemporaryDirectory() as folder:
            repo = Path(folder)
            # Use the same explicit environment as snapshot. Restoring a mock of os.environ
            # can lose empty variables in the native Windows environment inherited by Git.
            def git(*args):
                return passes.git(repo, "-c", "user.name=t", "-c", "user.email=t@example.com", *args)

            git("init", "-q")
            for name in ("kept", "edited"):
                (repo / name).write_text("one", encoding="utf-8")
            (repo / ".gitignore").write_text("*.cfg\n", encoding="utf-8")
            (repo / "cfg").mkdir()
            (repo / "cfg/local.cfg").write_text("one", encoding="utf-8")
            git("add", "-A")
            git("commit", "-q", "-m", "first")
            before = passes.files_of(repo, passes.snapshot(repo))
            (repo / "edited").write_text("two", encoding="utf-8")
            (repo / "new").write_text("one", encoding="utf-8")
            after = passes.files_of(repo, passes.snapshot(repo))
            self.assertEqual(sorted(after), [".gitignore", "edited", "kept", "new"])
            self.assertEqual(after["kept"], before["kept"])
            self.assertNotEqual(after["edited"], before["edited"])
            ignored = passes.ignored_files(repo)
            self.assertEqual(list(ignored), ["cfg/local.cfg"])
            (repo / "cfg/local.cfg").write_text("two", encoding="utf-8")
            self.assertNotEqual(passes.ignored_files(repo), ignored)
            self.assertEqual(git("diff", "--cached", "--name-only"), "")


class Reads(unittest.TestCase):
    def test_opened_files_listed_folders_and_named_files_are_inputs(self):
        with tempfile.TemporaryDirectory() as folder:
            repo = Path(folder).resolve()
            for name in ("inputs/a.json", "inputs/plan.json", "own/out.json"):
                (repo / name).parent.mkdir(exist_ok=True)
                (repo / name).write_text('{"ui": "exec inputs/plan.json"}', encoding="utf-8")
            passes.record_reads(repo, repo / "own")
            passes.USED.files, passes.USED.about = set(), set()
            try:
                (repo / "own/out.json").read_text(encoding="utf-8")
                os.listdir(repo / "inputs")
                self.assertEqual(passes.USED.files, {"inputs/"})
                # What an earlier run wrote names the plan too, and is none of the inputs.
                passes.record_launch(repo, ["--map", "a", "--io-trace", "own/out.json"])
                self.assertEqual((passes.USED.files, passes.USED.about), ({"inputs/"}, {"map"}))
                passes.record_launch(repo, ["--map", "a", "--movement-script", "inputs/a.json"])
                self.assertEqual(passes.USED.files, {"inputs/", "inputs/a.json", "inputs/plan.json"})
                self.assertEqual(passes.USED.about, {"map", "console"})
            finally:
                passes.USED.files = passes.USED.about = None


class Changed(unittest.TestCase):
    MENU = {"group": "ui", "about": [], "inputs": {"test-inputs/menu.json": "1"}, "code_changed": False}
    PLAY = {"group": "gameplay", "about": ["map"], "inputs": {"test-inputs/bevy-door.json": "1",
            "test-inputs/expected/bevy-door.json": "1"}, "code_changed": False}
    SHADOWS = {"group": "ui", "about": ["map", "pictures"], "inputs": {}, "code_changed": True}
    COVERAGE = {"group": "gameplay", "about": [], "inputs": {"test-inputs/": "1"}, "code_changed": False}

    def test_the_table(self):
        for path, menu, play, shadows, coverage in (
            ("docs/DESIGN.md", False, False, False, False),
            ("crates/hl2-simulation/src/ai/tests.rs", False, False, False, False),
            ("crates/hl2-simulation/src/ai/zombie.rs", False, True, True, True),
            ("crates/hl2-ui/src/hud.rs", True, False, True, False),
            ("crates/hl2-bevy/assets/shaders/source.wesl", False, False, True, False),
            ("crates/hl2-bevy/src/launch.rs", True, True, True, True),
            ("crates/modkit-core/src/lib.rs", True, True, True, True),
            ("some/new/file", True, True, True, True),
            ("test-inputs/bevy-door.json", False, True, False, True),
            ("test-inputs/expected/bevy-door.json", False, True, False, False),
            ("test-inputs/expected/windows/bevy-door.json", False, False, False, False),
            ("test-inputs/expected/gaps/d1_a_01.json", False, False, False, False),
            ("test-inputs/routes/d1_a_01.json", False, False, False, False),
            ("scripts/checks/replays.py", False, False, True, False),
        ):
            checks = (self.MENU, self.PLAY, self.SHADOWS, self.COVERAGE)
            with self.subTest(path=path):
                self.assertEqual([changed.affected([path], c) for c in checks], [menu, play, shadows, coverage])

    def test_a_check_without_a_result_always_runs(self):
        self.assertTrue(changed.affected([], None))
        self.assertFalse(changed.affected([], self.MENU))


class Selection(unittest.TestCase):
    """What the runner leaves out, without launching the game."""

    def memory(self, folder, built=None, **env):
        with patch.dict(os.environ, env), patch.object(replays, "OUT", Path(folder)), \
                patch.object(replays.Memory, "state", staticmethod(lambda: ("tree", "shared", {}))):
            return replays.Memory(replays.code_of(replays.CHECKS), built)

    def test_real_time_named_and_fresh_checks_run_although_they_passed(self):
        checks = [c for c in replays.CHECKS if c.name in ("submenus", "console")]
        with tempfile.TemporaryDirectory() as folder, contextlib.redirect_stdout(io.StringIO()):
            memory = self.memory(folder)
            for check in checks:
                memory.passes.add(check.name, memory.codes[check.name], True, [], [])
            names = lambda **env: [c.name for c in self.needed(memory, checks, env)]
            self.assertEqual(names(), ["console"])
            self.assertEqual(names(FRESH="1"), ["submenus", "console"])
            self.assertEqual(names(ONLY="submenus console"), ["submenus", "console"])
            self.assertFalse(self.memory(folder, PART="drag").on)
            self.assertFalse(self.memory(folder, UPDATE_EXPECTED="1").on)

    @staticmethod
    def needed(memory, checks, env):
        cleared = {k: v for k, v in os.environ.items() if k not in ("ONLY", "FRESH", "CHANGED")}
        with patch.dict(os.environ, {**cleared, **env}, clear=True):
            return memory.needed(checks)

    def test_a_complete_pass_needs_a_build_of_the_same_sources(self):
        every = [c for c in replays.CHECKS if c.category == "shared"]
        for built, complete in ((None, None), ("older", None), ("tree", "tree")):
            with self.subTest(built=built), tempfile.TemporaryDirectory() as folder, \
                    contextlib.redirect_stdout(io.StringIO()):
                memory = self.memory(folder, built)
                state = staticmethod(lambda: ("tree", "shared", {}))
                with patch.object(replays.Memory, "state", state), patch.dict(os.environ, {"CHANGED": ""}):
                    memory.keep(every, [(every[0], (True, "", 1., set(), set()))])
                self.assertEqual(memory.passes.data.get("complete"), complete)

    def test_changed_without_a_complete_pass_leaves_nothing_out(self):
        checks = [c for c in replays.CHECKS if c.name == "submenus"]
        with tempfile.TemporaryDirectory() as folder, contextlib.redirect_stdout(io.StringIO()):
            memory = self.memory(folder)
            self.assertEqual(self.needed(memory, checks, {"CHANGED": "1"}), checks)


if __name__ == "__main__":
    unittest.main()
