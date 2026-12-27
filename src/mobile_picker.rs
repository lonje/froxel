//! System document pickers for Android and iOS. The small Java
//! activity in packaging/android publishes a private copy and an atomic result.
//! The editor uses its normal unsaved-document prompt before opening the copy.

#[cfg(target_os = "ios")]
#[path = "ios_picker.rs"]
mod ios;
#[cfg(target_os = "ios")]
pub use ios::{open, pending, poll};

#[cfg(any(target_os = "android", test))]
use std::path::Path;
#[cfg(target_os = "android")]
use std::path::PathBuf;

#[cfg(target_os = "android")]
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Mutex,
};

#[cfg(target_os = "android")]
static PENDING: AtomicBool = AtomicBool::new(false);
#[cfg(target_os = "android")]
static ERROR: Mutex<Option<String>> = Mutex::new(None);

#[cfg(target_os = "android")]
fn folder() -> Option<PathBuf> {
    Some(crate::android_data_dir()?.join("vox-picker"))
}

/// Do not use a provider-supplied name as a path. This is only a name hint
/// for Save As; the provider's own document remains untouched.
fn model_name(name: &str) -> String {
    let last = name.rsplit(['/', '\\']).next().unwrap_or("");
    let stem = last
        .get(..last.len().saturating_sub(4))
        .filter(|_| last.to_ascii_lowercase().ends_with(".vox"))
        .unwrap_or(last);
    let clean: String = stem
        .chars()
        .filter(|ch| !ch.is_control())
        .map(|ch| if ch == ':' { '_' } else { ch })
        .take(100)
        .collect();
    match clean.trim() {
        "" | "." | ".." => "Model".into(),
        name => name.to_owned(),
    }
}

pub(crate) fn export_name(name: &str) -> String {
    format!("{}.glb", model_name(name))
}

type Picked = Result<Option<(String, Vec<u8>)>, String>;

/// The result marker is written only after the stream has closed. Consume it
/// exactly once, including cancellation and error; never touch a user file.
#[cfg(any(target_os = "android", test))]
fn take_result(dir: &Path) -> Option<Picked> {
    let marker = dir.join("result.json");
    let bytes = match crate::fs::read(&marker) {
        Ok(bytes) => bytes,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return None,
        Err(e) => return Some(Err(e.to_string())),
    };
    if let Err(e) = crate::fs::remove_file(&marker) {
        return Some(Err(e.to_string()));
    }
    let selected = dir.join("selected.vox");
    let result = (|| {
        let value: serde_json::Value = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
        if value["cancelled"].as_bool() == Some(true) {
            return Ok(None);
        }
        if let Some(error) = value["error"].as_str() {
            return Err(error.to_owned());
        }
        let name = value["name"]
            .as_str()
            .ok_or("Invalid file picker result.")?;
        let data = crate::fs::read(&selected).map_err(|e| e.to_string())?;
        Ok(Some((model_name(name), data)))
    })();
    let _ = crate::fs::remove_file(&selected);
    Some(result)
}

#[cfg(target_os = "android")]
pub fn pending() -> bool {
    PENDING.load(Ordering::Acquire)
}

#[cfg(target_os = "android")]
pub fn open() -> Result<(), String> {
    if pending() {
        return Ok(());
    }
    let app = crate::ANDROID_APP
        .lock()
        .map_err(|e| e.to_string())?
        .clone()
        .ok_or("Android activity is unavailable.")?;
    let dir = folder().ok_or("Android data folder is unavailable.")?;
    crate::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    // A previous interrupted picker must not return an unrelated model.
    // If the process died during a provider copy, delete only its temporary
    // staging files in the private picker folder before starting again.
    for entry in crate::fs::read_dir(&dir)
        .map_err(|e| e.to_string())?
        .flatten()
    {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if name.starts_with("selected-") && name.ends_with(".part") {
            let _ = crate::fs::remove_file(entry.path());
        }
    }
    for name in [
        "result.json",
        "result.json.bak",
        "result.json.new",
        "selected.vox",
    ] {
        match crate::fs::remove_file(dir.join(name)) {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(e.to_string()),
        }
    }
    PENDING.store(true, Ordering::Release);
    let owner = app.clone();
    app.run_on_java_main_thread(Box::new(move || {
        let active = crate::ANDROID_APP.lock().ok().and_then(|slot| slot.clone());
        if !active.is_some_and(|active| active.activity_as_ptr() == owner.activity_as_ptr()) {
            if let Ok(mut slot) = ERROR.lock() {
                *slot = Some(
                    "Android activity was replaced. Please try opening the file again.".into(),
                );
            }
            PENDING.store(false, Ordering::Release);
            return;
        }
        if let Err(error) = launch(&owner) {
            if let Ok(mut slot) = ERROR.lock() {
                *slot = Some(error.to_string());
            }
            PENDING.store(false, Ordering::Release);
        }
    }));
    Ok(())
}

#[cfg(target_os = "android")]
fn launch(app: &android_activity::AndroidApp) -> jni::errors::Result<()> {
    use jni::objects::JObject;
    use jni::refs::Global;
    use jni::{jni_sig, jni_str, JValue, JavaVM};

    let vm = unsafe { JavaVM::from_raw(app.vm_as_ptr().cast()) };
    vm.attach_current_thread(|env| {
        let result = (|| {
            let raw = app.activity_as_ptr() as jni::sys::jobject;
            let activity = unsafe { env.as_cast_raw::<Global<JObject>>(&raw)? };
            let intent =
                env.new_object(jni_str!("android/content/Intent"), jni_sig!(() -> ()), &[])?;
            let package = env
                .call_method(
                    activity.as_ref(),
                    jni_str!("getPackageName"),
                    jni_sig!(() -> java.lang.String),
                    &[],
                )?
                .l()?;
            let class = env.new_string("com.lonje.froxel.VoxPickerActivity")?;
            env.call_method(
                &intent,
                jni_str!("setClassName"),
                jni_sig!((java.lang.String, java.lang.String) -> android.content.Intent),
                &[JValue::Object(&package), JValue::Object(&class)],
            )?;
            env.call_method(
                activity.as_ref(),
                jni_str!("startActivity"),
                jni_sig!((android.content.Intent) -> ()),
                &[JValue::Object(&intent)],
            )?;
            Ok(())
        })();
        // A failed startActivity can leave ActivityNotFoundException pending
        // (for example, the un-repackaged cargo-apk debug build). Do not let it
        // escape when the Java UI thread returns from the native callback.
        if env.exception_check() {
            env.exception_clear();
        }
        result
    })
}

#[cfg(target_os = "android")]
pub fn poll() -> Option<Picked> {
    if let Ok(mut error) = ERROR.lock() {
        if let Some(error) = error.take() {
            return Some(Err(error));
        }
    }
    let result = take_result(&folder()?)?;
    PENDING.store(false, Ordering::Release);
    Some(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn selected_file_is_a_single_use_copy() {
        let dir = tempfile::tempdir().unwrap();
        let source = dir.path().join("source file.VOX");
        crate::fs::write(&source, b"VOX bytes").unwrap();
        crate::fs::copy(&source, dir.path().join("selected.vox")).unwrap();
        assert!(take_result(dir.path()).is_none());
        crate::fs::write(
            dir.path().join("result.json"),
            br#"{"name":"../source file.VOX"}"#,
        )
        .unwrap();
        let (name, bytes) = take_result(dir.path()).unwrap().unwrap().unwrap();
        assert_eq!(name, "source file");
        assert_eq!(bytes, b"VOX bytes");
        assert_eq!(crate::fs::read(source).unwrap(), bytes);
        assert!(!dir.path().join("selected.vox").exists());
        assert!(take_result(dir.path()).is_none());
    }

    #[test]
    fn provider_names_cannot_escape_the_export_folder() {
        assert_eq!(export_name("../../elsewhere"), "elsewhere.glb");
        assert_eq!(export_name(".."), "Model.glb");
        assert_eq!(export_name("name:with-control\n"), "name_with-control.glb");
    }

    #[test]
    fn cancelled_or_failed_picker_does_not_open_a_document() {
        let dir = tempfile::tempdir().unwrap();
        let marker = dir.path().join("result.json");
        crate::fs::write(&marker, br#"{"cancelled":true}"#).unwrap();
        assert!(take_result(dir.path()).unwrap().unwrap().is_none());
        crate::fs::write(&marker, br#"{"error":"unavailable"}"#).unwrap();
        assert_eq!(take_result(dir.path()).unwrap().unwrap_err(), "unavailable");
        assert!(take_result(dir.path()).is_none());
    }
}
