# SPDX-License-Identifier: MIT
import unreal

if hasattr(unreal, "ToolMenus") and "-run=" not in unreal.SystemLibrary.get_command_line().lower():
    import froxel_editor
    froxel_editor.register()
