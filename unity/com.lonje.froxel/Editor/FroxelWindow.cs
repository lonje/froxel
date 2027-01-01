// SPDX-License-Identifier: MIT
using System;
using System.Collections.Generic;
using System.IO;
using System.Threading.Tasks;
using Newtonsoft.Json;
using Newtonsoft.Json.Linq;
using UnityEditor;
using UnityEngine;

namespace Froxel.Editor
{
    public class FroxelWindow : EditorWindow
    {
        string session = Environment.GetEnvironmentVariable("FROXEL_SESSION") ?? "";
        string message = "Choose the session file printed by Froxel.";
        JArray schema;
        readonly Dictionary<string, string> lists = new Dictionary<string, string>();
        Vector2 scroll;
        bool busy, failed, follow, colliderOnBake;
        long? saves;
        double nextPoll;

        [MenuItem("Window/Froxel Bridge")]
        static void ShowBridge() => GetWindow<FroxelWindow>("Froxel Bridge");

        void OnGUI()
        {
            using var disabled = new EditorGUI.DisabledScope(busy);
            EditorGUILayout.LabelField("Froxel session", EditorStyles.boldLabel);
            using (new EditorGUILayout.HorizontalScope())
            {
                var path = EditorGUILayout.TextField(session);
                if (GUILayout.Button("Browse", GUILayout.Width(75)))
                {
                    var selected = EditorUtility.OpenFilePanel("Froxel session", Path.GetTempPath(), "json");
                    if (selected.Length > 0) path = selected;
                }
                if (path != session)
                {
                    session = path;
                    schema = null;
                    follow = false;
                    saves = null;
                }
            }
            if (GUILayout.Button("Read parameters")) Run("describe");
            EditorGUILayout.HelpBox(busy ? "Waiting for Froxel…" : message,
                failed ? MessageType.Error : MessageType.Info);
            if (schema == null) return;

            scroll = EditorGUILayout.BeginScrollView(scroll);
            foreach (JObject p in schema)
            {
                string id = (string)p["id"];
                var label = new GUIContent(p["objectName"] + " / " + p["name"], id);
                var value = p["value"];
                switch ((string)p["type"])
                {
                    case "bool":
                        p["value"] = EditorGUILayout.Toggle(label, (bool)value);
                        break;
                    case "int":
                        p["value"] = EditorGUILayout.IntSlider(label, (int)value, (int)p["min"], (int)p["max"]);
                        break;
                    case "float":
                        p["value"] = EditorGUILayout.Slider(label, (float)value, (float)p["min"], (float)p["max"]);
                        break;
                    case "color":
                        var c = EditorGUILayout.ColorField(label, new Color((float)value[0], (float)value[1], (float)value[2]), true, false, false);
                        p["value"] = new JArray(c.r, c.g, c.b);
                        break;
                    default:
                        lists[id] = EditorGUILayout.TextField(label, lists[id]);
                        break;
                }
            }
            EditorGUILayout.EndScrollView();
            if (schema.Count > 0 && GUILayout.Button("Apply parameters and import")) Run("evaluate");
            if (GUILayout.Button("Import current model")) Run("export");
            colliderOnBake = EditorGUILayout.ToggleLeft("Add a bounding box collider to the baked prefab", colliderOnBake);
            if (GUILayout.Button("Bake a separate copy")) Run("export", true);
            var enabled = EditorGUILayout.ToggleLeft("Refresh imported model on Froxel save", follow);
            if (enabled != follow)
            {
                follow = enabled;
                saves = null;
            }
        }

        void Update()
        {
            if (!follow || busy || EditorApplication.timeSinceStartup < nextPoll) return;
            nextPoll = EditorApplication.timeSinceStartup + 1;
            Run("status");
        }

        static GameObject BakePrefab(GameObject model, string source, bool collider, out string path)
        {
            path = AssetDatabase.GenerateUniqueAssetPath(Path.ChangeExtension(source, ".prefab"));
            // Work on a temporary instance. Keep the imported mesh and material
            // references in the separate GLB, never in the live Model.glb.
            var instance = Instantiate(model);
            try
            {
                instance.name = Path.GetFileNameWithoutExtension(path);
                if (collider)
                {
                    var renderers = instance.GetComponentsInChildren<Renderer>(true);
                    var bounds = renderers[0].bounds;
                    foreach (var renderer in renderers) bounds.Encapsulate(renderer.bounds);
                    var box = instance.AddComponent<BoxCollider>();
                    box.center = instance.transform.InverseTransformPoint(bounds.center);
                    var size = instance.transform.InverseTransformVector(bounds.size);
                    box.size = new Vector3(Mathf.Abs(size.x), Mathf.Abs(size.y), Mathf.Abs(size.z));
                }
                var prefab = PrefabUtility.SaveAsPrefabAsset(instance, path);
                if (!prefab) throw new InvalidOperationException("Could not save " + path);
                return prefab;
            }
            finally { DestroyImmediate(instance); }
        }

        async void Run(string op, bool bake = false)
        {
            if (busy) return;
            busy = true;
            failed = false;
            try
            {
                JObject values = null;
                if (op == "evaluate")
                {
                    values = new JObject();
                    foreach (JObject p in schema)
                    {
                        string id = (string)p["id"];
                        values[id] = lists.TryGetValue(id, out var text) ? JArray.Parse(text) : p["value"];
                    }
                }
                var file = session;
                var reply = await Task.Run(() => Bridge.Call(file, op, values));
                if (!this) return;
                if (op == "describe")
                {
                    schema = (JArray)reply["parameters"];
                    lists.Clear();
                    foreach (JObject p in schema)
                        if (p["maxLen"] != null) lists[(string)p["id"]] = p["value"].ToString(Formatting.None);
                    message = $"Froxel {reply["server"]} · {schema.Count} parameters";
                    return;
                }
                if (op == "status")
                {
                    long current = (long)reply["saves"];
                    if (saves == current) return;
                    saves = current;
                    reply = await Task.Run(() => Bridge.Call(file, "export"));
                    if (!this) return;
                }
                var dest = "Assets/Froxel/Model.glb";
                Directory.CreateDirectory("Assets/Froxel");
                if (bake) dest = AssetDatabase.GenerateUniqueAssetPath("Assets/Froxel/Baked.glb");
                var temp = FileUtil.GetUniqueTempPathInProject();
                try
                {
                    await Task.Run(() => File.Copy((string)reply["path"], temp));
                    if (!this) return;
                    if (File.Exists(dest)) File.Replace(temp, dest, null);
                    else File.Move(temp, dest);
                }
                finally { File.Delete(temp); }
                AssetDatabase.ImportAsset(dest, ImportAssetOptions.ForceSynchronousImport | ImportAssetOptions.ForceUpdate);
                var model = AssetDatabase.LoadAssetAtPath<GameObject>(dest);
                if (!model || !model.GetComponentInChildren<Renderer>(true)) throw new InvalidOperationException("Check the glTFast importer in the Console.");
                if (bake) model = BakePrefab(model, dest, colliderOnBake, out dest);
                if (op != "status") EditorGUIUtility.PingObject(model);
                message = "Imported " + dest + ". Drag it into the scene.";
            }
            catch (Exception e)
            {
                follow = false;
                failed = true;
                message = e.Message;
            }
            finally
            {
                busy = false;
                if (this) Repaint();
            }
        }
    }
}
