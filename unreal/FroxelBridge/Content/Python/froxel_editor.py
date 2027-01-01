# SPDX-License-Identifier: MIT
"""Froxel editor actions. Interchange runs only on Unreal's game thread."""
from concurrent.futures import ThreadPoolExecutor
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import time

import unreal
from froxel_client import request, session_path

ROOT = Path(unreal.Paths.convert_relative_path_to_full(unreal.Paths.project_saved_dir())) / "FroxelBridge"
SETTINGS = ROOT / "parameters.json"
POOL = ThreadPoolExecutor(max_workers=1)
pending = None
watching = False
previous = None
next_poll = 0
ticker = None
last_mesh_type = None


def settings():
    if not SETTINGS.exists():
        return {"session": "", "values": {}}
    return json.loads(SETTINGS.read_text(encoding="utf-8-sig"))


def edit(config):
    ROOT.mkdir(parents=True, exist_ok=True)
    SETTINGS.write_text(json.dumps(config, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
    if sys.platform == "win32":
        subprocess.Popen(["notepad.exe", str(SETTINGS)])
    else:
        subprocess.Popen(["open", "-t", str(SETTINGS)] if sys.platform == "darwin"
                         else ["xdg-open", str(SETTINGS)])


def fetch(action, last):
    config = settings()
    path = session_path(config)
    if action == "describe":
        params = request(path, "describe")["parameters"]
        config["values"] = {p["id"]: p["value"] for p in params}
        config["schema"] = params
        return config, None
    if action == "watch":
        stamp = (path, request(path, "status")["saves"])
        if stamp == last:
            return None, stamp
    else:
        stamp = None
    source = (request(path, "evaluate", config["values"]) if action == "evaluate"
              else request(path, "export"))
    ROOT.mkdir(parents=True, exist_ok=True)
    name = "Baked_" + str(time.time_ns()) if action == "bake" else "Model"
    target = ROOT / (name + ".glb")
    temp = target.with_suffix(".tmp")
    shutil.copyfile(source, temp)
    temp.replace(target)
    return target, stamp


def import_model(file, focus):
    global last_mesh_type
    task = unreal.AssetImportTask()
    folder = "/Game/Froxel/" + file.stem
    for key, value in {"automated": True, "filename": str(file), "destination_path": folder,
                       "replace_existing": True, "save": True, "async_": False}.items():
        task.set_editor_property(key, value)
    unreal.AssetToolsHelpers.get_asset_tools().import_asset_tasks([task])
    objects = task.get_objects()
    meshes = [obj for obj in objects if isinstance(obj, (unreal.StaticMesh, unreal.SkeletalMesh))]
    if not meshes:
        raise RuntimeError("No mesh imported. Check Interchange glTF support and the Output Log.")
    if file.stem == "Model":
        # Interchange keeps the old asset when a rig is added or removed.
        # Deleting it would break references in existing levels.
        mesh_type = meshes[0].get_class().get_name()
        if last_mesh_type is not None and mesh_type != last_mesh_type:
            unreal.log_warning("Froxel mesh type changed. Existing actors keep their original mesh. "
                               "Use the newly imported mesh: " + meshes[0].get_path_name())
        last_mesh_type = mesh_type
    if focus:
        unreal.EditorAssetLibrary.sync_browser_to_objects([obj.get_path_name() for obj in meshes])
    unreal.log("Froxel imported " + folder)


def fail(error):
    global watching
    watching = False
    unreal.log_error("Froxel Bridge - " + str(error))
    unreal.EditorDialog.show_message("Froxel Bridge", str(error), unreal.AppMsgType.OK)


def start(action):
    global pending, watching, previous, next_poll
    if action == "watch" and watching:
        watching = False
        unreal.log("Froxel refresh stopped")
        return
    if pending:
        unreal.log_warning("Froxel is busy")
        return
    if action == "edit":
        try:
            edit(settings())
        except Exception as error:
            fail(error)
        return
    if action == "watch":
        watching = True
        previous = None
        next_poll = time.monotonic() + 1
        unreal.log("Froxel refresh started")
    pending = action, POOL.submit(fetch, action, previous)


def tick(delta):
    global pending, previous, next_poll
    if pending:
        action, future = pending
        if not future.done():
            return
        try:
            data, stamp = future.result()
            if action == "describe":
                edit(data)
            elif action != "watch" or watching:
                if data is not None:
                    import_model(data, action != "watch")
                if action == "watch":
                    previous = stamp
        except Exception as error:
            fail(error)
        finally:
            pending = None
    elif watching and time.monotonic() >= next_poll:
        next_poll = time.monotonic() + 1
        pending = "watch", POOL.submit(fetch, "watch", previous)


def register():
    global ticker
    if ticker is not None:
        return
    menus = unreal.ToolMenus.get()
    tools = menus.extend_menu("LevelEditor.MainMenu.Tools")
    menu = tools.add_sub_menu("FroxelBridge", "Froxel", "FroxelBridge", "Froxel Bridge")
    actions = [
        ("export", "Import Current Model", "Update /Game/Froxel/Model from the open document"),
        ("watch", "Toggle Refresh on Save", "Follow Froxel saves or stop following"),
        ("bake", "Bake Separate Copy", "Import a snapshot in a new folder"),
        ("describe", "Read Parameters", "Replace local values with the current Froxel parameters"),
        ("edit", "Edit Parameters", "Edit the session path and values in a local JSON file"),
        ("evaluate", "Apply Parameters and Import", "Run scripts with the saved values and import the result"),
    ]
    for key, label, hint in actions:
        entry = unreal.ToolMenuEntry(name="Froxel_" + key, type=unreal.MultiBlockType.MENU_ENTRY)
        entry.set_label(label)
        entry.set_tool_tip(hint)
        entry.set_string_command(unreal.ToolMenuStringCommandType.PYTHON, "",
                                 "import froxel_editor; froxel_editor.start(" + repr(key) + ")")
        menu.add_menu_entry("Froxel", entry)
    menus.refresh_all_widgets()
    ticker = unreal.register_slate_post_tick_callback(tick)
