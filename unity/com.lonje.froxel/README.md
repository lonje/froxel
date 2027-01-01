# Froxel Bridge for Unity 6

In Package Manager, use **Install package from tarball** on the Unity
download or **Install package from disk** on this folder's package.json.
Unity resolves glTFast and Newtonsoft JSON from the Unity registry.

1. Start Froxel with a model and the bridge enabled. For example, from the
   Froxel checkout run `froxel bridge --input tests/fixtures/examples/lily_pad.vox --port 0`.
2. Open **Window → Froxel Bridge**. Paste the printed path to session.json
   or use Browse. The window also reads FROXEL_SESSION at startup.
3. Choose **Read parameters**. Use **Import current model** for an unchanged
   export or **Apply parameters and import** to run the scripts. Lists use
   JSON. Applying edits changes the document in Froxel.
4. Drag Assets/Froxel/Model.glb into the scene. Reserve this file for bridge
   updates. Enable refresh on save to reimport it while the window is open.
   Reread parameters when the script changes. **Bake a separate copy** saves
   the current model to a new GLB, independent of subsequent updates.

Keep the original session file private and outside the project. Stop refresh
before switching documents. Imported files remain usable after Froxel closes.

Bake also creates a prefab alongside its GLB. Keep the pair together. Enable
**Add a bounding box collider** before baking for a single BoxCollider around
the imported renderers at rest. It does not follow individual bones or use
marker boxes. The package requires Unity's Animation, Image Conversion and
Physics modules for clips, palette textures and colliders respectively.
