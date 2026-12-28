//! GameActivity owns the VM and activity reference. The picker runs before
//! android_main, so validation takes a path and never tries to find an Activity.
use bevy::android::ANDROID_APP;
use jni::objects::{JClass, JObject, JString};
use jni::{errors::Result, JNIEnv, JavaVM};
use std::ffi::{c_char, CStr, CString};
use std::path::Path;

unsafe extern "C" {
    fn azs_valid_data(path: *const c_char) -> bool;
}

fn valid(data: &Path) -> bool {
    CString::new(data.as_os_str().as_encoded_bytes())
        .is_ok_and(|s| unsafe { azs_valid_data(s.as_ptr()) })
}

#[unsafe(no_mangle)]
extern "system" fn Java_com_anjing_azeroth_roguelike_InstallActivity_validData(
    mut env: JNIEnv,
    _: JClass,
    path: JString,
) -> jni::sys::jboolean {
    let Ok(path) = env.get_string(&path) else {
        return 0;
    };
    valid(Path::new(&String::from(path))).into()
}

fn with_activity<T>(call: impl FnOnce(&mut JNIEnv, &JObject) -> Result<T>) -> Option<T> {
    let app = ANDROID_APP.get()?;
    // SAFETY: GameActivity keeps both pointers alive for android_main. Borrow
    // its global reference, never delete it or keep it past this call.
    let vm = unsafe { JavaVM::from_raw(app.vm_as_ptr().cast()) }.ok()?;
    let mut env = vm.attach_current_thread().ok()?;
    let activity = unsafe { JObject::from_raw(app.activity_as_ptr().cast()) };
    let result = env.with_local_frame(8, |env| call(env, &activity));
    if result.is_err() {
        // A denied paste must not leave a pending exception on the game thread.
        let _ = env.exception_clear();
    }
    result.ok()
}

#[unsafe(no_mangle)]
extern "C" fn azs_paste() -> *mut c_char {
    let text = with_activity(|env, activity| {
        let raw = env
            .call_method(activity, "readClipboard", "()Ljava/lang/String;", &[])?
            .l()?;
        if raw.is_null() {
            return Ok(None);
        }
        let value = JString::from(raw);
        let text: String = env.get_string(&value)?.into();
        Ok(CString::new(text).ok())
    });
    // SAFETY: the clipboard backend frees the copy with libc::free.
    text.flatten().map_or(std::ptr::null_mut(), |s| unsafe {
        libc::strdup(s.as_ptr())
    })
}

#[unsafe(no_mangle)]
unsafe extern "C" fn azs_copy(text: *const c_char) -> bool {
    // SAFETY: HostClipboard holds the CString for this synchronous call.
    let Ok(value) = unsafe { CStr::from_ptr(text) }.to_str() else {
        return false;
    };
    with_activity(|env, activity| {
        let text = env.new_string(value)?;
        env.call_method(
            activity,
            "writeClipboard",
            "(Ljava/lang/String;)V",
            &[(&text).into()],
        )?;
        Ok(())
    })
    .is_some()
}

pub(super) fn cache_dir() -> Option<String> {
    with_activity(|env, activity| {
        let dir = env
            .call_method(activity, "getCacheDir", "()Ljava/io/File;", &[])?
            .l()?;
        let path = env
            .call_method(&dir, "getAbsolutePath", "()Ljava/lang/String;", &[])?
            .l()?;
        let path = JString::from(path);
        let result: String = env.get_string(&path)?.into();
        Ok(result)
    })
}

pub(super) fn use_imported_data() -> bool {
    with_activity(|env, activity| {
        env.call_method(activity, "useImportedData", "()Z", &[])?
            .z()
    })
    .unwrap_or(false)
}
