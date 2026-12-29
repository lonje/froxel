#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""Build the Unity Package Manager tarball and the Unreal project plugin zip."""
import io
import json
from pathlib import Path
import sys
import tarfile
import zipfile

from sync_versions import root, cargo_version


def package(out):
    version = cargo_version()
    unity = root / "unity/com.lonje.froxel"
    unreal = root / "unreal/FroxelBridge"
    if (json.loads((unity / "package.json").read_text())["version"] != version
            or json.loads((unreal / "FroxelBridge.uplugin").read_text())["VersionName"] != version):
        raise ValueError("Run tools/sync_versions.py first")
    out.mkdir(exist_ok=True, parents=True)
    prefix = f"froxel-{version}"
    with tarfile.open(out / f"{prefix}-unity.tgz", "w:gz") as tar:
        files = ["package.json", "README.md", "Editor/Froxel.Editor.asmdef",
                 "Editor/Bridge.cs", "Editor/FroxelWindow.cs"]
        for name in files + [f + ".meta" for f in files] + ["Editor.meta", "LICENSE"]:
            data = ((root if name == "LICENSE" else unity) / name).read_bytes()
            info = tarfile.TarInfo("package/" + name)
            info.size = len(data)
            tar.addfile(info, io.BytesIO(data))
    with zipfile.ZipFile(out / f"{prefix}-unreal.zip", "w", zipfile.ZIP_DEFLATED) as archive:
        for name in ["FroxelBridge.uplugin", "README.md", "Content/Python/init_unreal.py",
                     "Content/Python/froxel_client.py", "Content/Python/froxel_editor.py", "LICENSE"]:
            archive.write((root if name == "LICENSE" else unreal) / name, "FroxelBridge/" + name)


if __name__ == "__main__":
    package(Path(sys.argv[1]))
