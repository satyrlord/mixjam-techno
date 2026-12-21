"""Check installer ownership without modifying the user's registry or reviews."""

from pathlib import Path
import unittest


SCRIPT = Path(__file__).resolve().parents[2] / "installer/mixjam-techno.iss"


def entries(section):
    text = SCRIPT.read_text(encoding="utf-8").split(f"[{section}]\n", 1)[1]
    for line in text.splitlines():
        if line.startswith("["):
            break
        if line and not line.startswith(";"):
            fields = (field.split(": ", 1) for field in line.split("; "))
            yield {name: value.strip('"') for name, value in fields}


class InstallerOwnershipTests(unittest.TestCase):
    def test_only_the_update_handoff_requests_a_silent_relaunch(self):
        run = list(entries("Run"))
        self.assertIn("skipifsilent", run[0]["Flags"])
        self.assertEqual(len(run), 2)
        self.assertEqual(run[1]["Filename"], run[0]["Filename"])
        self.assertEqual(run[1]["Check"], "RestartAfterUpdate")
        for flag in ("nowait", "skipifnotsilent"):
            self.assertIn(flag, run[1]["Flags"])
        self.assertIn("ExpandConstant('{param:MIXJAMRESTART|0}') = '1'",
                      SCRIPT.read_text(encoding="utf-8"))

    def test_only_our_named_handler_is_removed_from_the_shared_extension(self):
        extension = r"Software\Classes\.mixjam"
        handlers = [item for item in entries("Registry")
                    if item["Subkey"].startswith(extension)]
        self.assertEqual(len(handlers), 1)
        handler = handlers[0]
        self.assertEqual(handler["Subkey"], extension + r"\OpenWithProgids")
        self.assertEqual(handler["ValueName"], "MixJamTechno.Song")
        self.assertEqual(set(handler["Flags"].split()),
                         {"uninsdeletevalue", "uninsdeletekeyifempty"})

    def test_upgrade_and_uninstall_keep_edited_review_files(self):
        files = {item["Source"]: item for item in entries("Files")}
        reviews = r"assets\album-review\*.json"
        self.assertEqual(files[r"{#SourceDir}\*"]["Excludes"], reviews)
        seed = files[r"{#SourceDir}\assets\album-review\*.json"]
        self.assertLessEqual({"onlyifdoesntexist", "uninsneveruninstall"},
                             set(seed["Flags"].split()))
