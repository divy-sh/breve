use std::fs;
use std::path::{Path, PathBuf};

/// Directory name used to namespace this app's files under the OS's local
/// data directory, e.g. `~/Library/Application Support/com.breve.ai` on
/// macOS, `~/.local/share/com.breve.ai` on Linux, or
/// `%LOCALAPPDATA%\com.breve.ai` on Windows. Android uses the app's private
/// files directory.
const APP_DIR_NAME: &str = "com.breve.ai";

#[cfg(target_os = "android")]
fn app_local_data_dir() -> Result<PathBuf, String> {
    let context = ndk_context::android_context();
    let vm = unsafe { jni::JavaVM::from_raw(context.vm().cast()) }
        .map_err(|e| format!("Unable to access Android Java VM: {e}"))?;
    let mut env = vm
        .attach_current_thread()
        .map_err(|e| format!("Unable to attach to Android Java VM: {e}"))?;
    let context_object = unsafe { jni::objects::JObject::from_raw(context.context().cast()) };
    let files_dir = env
        .call_method(context_object, "getFilesDir", "()Ljava/io/File;", &[])
        .and_then(|value| value.l())
        .map_err(|e| format!("Unable to get Android app files directory: {e}"))?;
    let path = env
        .call_method(files_dir, "getAbsolutePath", "()Ljava/lang/String;", &[])
        .and_then(|value| value.l())
        .map_err(|e| format!("Unable to resolve Android app files directory: {e}"))?;
    let path = env
        .get_string(&jni::objects::JString::from(path))
        .map_err(|e| format!("Unable to read Android app files directory: {e}"))?
        .to_string_lossy()
        .into_owned();

    Ok(PathBuf::from(path).join(APP_DIR_NAME))
}

#[cfg(not(target_os = "android"))]
fn app_local_data_dir() -> Result<PathBuf, String> {
    let base = dirs::data_local_dir()
        .or_else(dirs::data_dir)
        .or_else(dirs::home_dir)
        .ok_or_else(|| {
            "Could not determine a local data directory for this platform".to_string()
        })?;
    Ok(base.join(APP_DIR_NAME))
}

/// Resolves `path` relative to this app's local data directory, creating
/// the directory (and any parents) if they don't already exist.
pub fn app_local_data<P: AsRef<Path>>(path: P) -> Result<PathBuf, String> {
    let dir = app_local_data_dir()?;
    if !dir.exists() {
        fs::create_dir_all(&dir)
            .map_err(|e| format!("Unable to create app local data directory: {}", e))?;
    }
    Ok(dir.join(path))
}
