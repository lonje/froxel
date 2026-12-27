//! Files returns an imported copy. Only its bytes and suggested name reach
//! the document switcher, never a writable path to the provider's original.
use super::{model_name, Picked};
use std::ffi::{c_char, CStr};
use std::io::Read;
use std::sync::Mutex;

type Reply = extern "C" fn(*const c_char, *const c_char, *const c_char);
#[link(name = "vox_picker", kind = "static")]
#[link(name = "UniformTypeIdentifiers", kind = "framework")]
unsafe extern "C" {
    fn froxel_pick_vox(reply: Reply);
}

enum State {
    Idle,
    Waiting,
    Ready(Picked),
}

static STATE: Mutex<State> = Mutex::new(State::Idle);

pub fn open() -> Result<(), String> {
    let mut state = STATE.lock().map_err(|e| e.to_string())?;
    if matches!(*state, State::Idle) {
        *state = State::Waiting;
        // The native side always schedules presentation asynchronously.
        unsafe { froxel_pick_vox(receive) };
    }
    Ok(())
}

pub fn pending() -> bool {
    STATE.lock().is_ok_and(|s| !matches!(*s, State::Idle))
}

pub fn poll() -> Option<Picked> {
    let mut state = STATE.lock().ok()?;
    if matches!(*state, State::Ready(_)) {
        if let State::Ready(result) = std::mem::replace(&mut *state, State::Idle) {
            return Some(result);
        }
    }
    None
}

extern "C" fn receive(name: *const c_char, path: *const c_char, error: *const c_char) {
    // VoxPicker.m owns each non-null NUL-terminated string for this call.
    let result = if !error.is_null() {
        Err(unsafe { CStr::from_ptr(error) }
            .to_string_lossy()
            .into_owned())
    } else if name.is_null() && path.is_null() {
        Ok(None)
    } else if name.is_null() || path.is_null() {
        Err("Files returned an incomplete selection.".into())
    } else {
        use std::os::unix::ffi::OsStrExt;
        let name = unsafe { CStr::from_ptr(name) }.to_string_lossy();
        let path = std::ffi::OsStr::from_bytes(unsafe { CStr::from_ptr(path) }.to_bytes());
        read_copy(&name, path)
    };
    if let Ok(mut state) = STATE.lock() {
        *state = State::Ready(result);
    }
}

fn read_copy(name: &str, path: &std::ffi::OsStr) -> Picked {
    const LIMIT: u64 = 128 * 1024 * 1024;
    let mut bytes = Vec::new();
    crate::fs::File::open(path)
        .and_then(|file| file.take(LIMIT + 1).read_to_end(&mut bytes))
        .map_err(|e| e.to_string())?;
    if bytes.len() as u64 > LIMIT {
        return Err("The selected file exceeds 128 MiB.".into());
    }
    Ok(Some((model_name(name), bytes)))
}
