# Froxel Bridge for Unreal Engine 5

Copy the whole FroxelBridge directory under the project's Plugins directory.
Enable **Froxel Bridge** in Edit → Plugins and restart. The editor needs
Python Editor Script Plugin, Editor Scripting Utilities and the default
Interchange glTF importer. The Python menu runs only in the editor.

1. Start one local bridge, for example
   `froxel bridge --input tests/fixtures/examples/lily_pad.vox --port 0`.
2. Open **Tools → Froxel Bridge → Import Current Model**. The plugin looks for
   one running session in your temp directory. With multiple sessions, set
   FROXEL_SESSION before starting Unreal or use **Edit Parameters** and put
   the absolute session.json path in the session field. Escape backslashes
   in JSON or use forward slashes. Never copy the token into your project.
3. Drag the imported mesh from Content/Froxel/Model into the level. Reserve
   that folder for reimports. **Toggle Refresh on Save** starts or stops
   automatic updates. **Bake Separate Copy** creates a new folder with an
   independent snapshot. Imports create saved assets, not a live level actor.
4. **Read Parameters** replaces local values with Froxel's current ones and
   opens Saved/FroxelBridge/parameters.json. Edit only the values object,
   using the schema for ranges and types. Save it, then choose **Apply
   Parameters and Import**. This runs the scripts and edits the document
   in Froxel. The GLB in Saved/FroxelBridge is the local reimport source.

The generated assets stay in Content when Froxel closes. Interchange controls
how meshes, materials and animation are split into assets.

When switching between static and skeletal meshes, Interchange keeps both
assets. The bridge selects the newly imported mesh on manual import and
logs a warning on type changes during a session. Assign the new mesh to an
appropriate actor. Existing level references are preserved.
