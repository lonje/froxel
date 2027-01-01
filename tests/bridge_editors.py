# SPDX-License-Identifier: MIT
"""Run the packaged Unreal client against a real local bridge and inspect both archives."""
import json
import os
from pathlib import Path
import subprocess
import sys
import tarfile
import tempfile
import unittest
import zipfile

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "unreal/FroxelBridge/Content/Python"))
sys.path.insert(0, str(ROOT / "tools"))
import froxel_client as client
from package_bridges import package
from sync_versions import cargo_version


class EditorTests(unittest.TestCase):
    def test_packages(self):
        with tempfile.TemporaryDirectory() as tmp:
            package(Path(tmp))
            version = cargo_version()
            with tarfile.open(Path(tmp) / f"froxel-{version}-unity.tgz") as tar:
                manifest = json.load(tar.extractfile("package/package.json"))
                self.assertEqual(manifest["version"], version)
                for module in ("animation", "imageconversion", "physics"):
                    self.assertIn("com.unity.modules." + module, manifest["dependencies"])
                for file in tar.getnames():
                    self.assertTrue(file.startswith("package/"))
                    if file.endswith((".cs", ".asmdef")):
                        self.assertIn(file + ".meta", tar.getnames())
            with zipfile.ZipFile(Path(tmp) / f"froxel-{version}-unreal.zip") as z:
                self.assertEqual(json.loads(z.read("FroxelBridge/FroxelBridge.uplugin"))["VersionName"], version)
                self.assertIn("FroxelBridge/Content/Python/init_unreal.py", z.namelist())
                for file in z.namelist():
                    if file.endswith(".py"):
                        compile(z.read(file), file, "exec")
                    self.assertNotIn("__pycache__", file)

    def test_session_restrictions(self):
        with tempfile.TemporaryDirectory() as tmp:
            file = Path(tmp) / "session.json"
            for override in [{"host": "example.com"}, {"port": True}, {"token": ""}, {"root": "/"}]:
                settings = dict(v=1, host="127.0.0.1", port=1, token="x", root=tmp)
                file.write_text(json.dumps({**settings, **override}))
                with self.assertRaises(ValueError):
                    client.request(file, "export")

    def test_lily_pad(self):
        binary = os.environ.get("FROXEL_BIN", ROOT / "target/debug/froxel")
        proc = subprocess.Popen(
            [binary, "bridge", "--input", ROOT / "tests/fixtures/examples/lily_pad.vox", "--port", "0"],
            stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True,
        )
        try:
            line = next(s for s in proc.stdout if s.startswith("FROXEL_SESSION="))
            path = client.session_path({"session": line.partition("=")[2].strip()})
            self.assertEqual(client.request(path, "status")["saves"], 0)
            params = client.request(path, "describe")["parameters"]
            values = {p["id"]: p["value"] for p in params}
            self.assertIn("0/radius", values)
            original = client.request(path, "export")
            before = original.read_bytes()
            values["0/radius"] = 14
            changed = client.request(path, "evaluate", values)
            self.assertNotEqual(changed, original)
            self.assertNotEqual(changed.read_bytes(), before)
            self.assertEqual(original.read_bytes(), before)
            with self.assertRaises(ValueError):
                client.request(path, "evaluate", {"0/radius": -1})
        finally:
            proc.terminate()
            proc.wait(timeout=10)
            proc.stdout.close()


if __name__ == "__main__":
    unittest.main()
