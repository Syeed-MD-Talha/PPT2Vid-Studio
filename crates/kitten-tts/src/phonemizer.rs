//! eSpeak NG is used for phonemes only; Kitten generates the actual audio.
//! eSpeak has global mutable state, so every FFI call is serialized.

use anyhow::{bail, ensure, Context, Result};
use libloading::Library;
use std::ffi::{c_char, c_int, c_void, CStr, CString};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

type Initialize = unsafe extern "C" fn(c_int, c_int, *const c_char, c_int) -> c_int;
type SetVoice = unsafe extern "C" fn(*const c_char) -> c_int;
type ToPhonemes = unsafe extern "C" fn(*mut *const c_void, c_int, c_int) -> *const c_char;

struct Espeak {
    // Own the library for the lifetime of the process; function pointers and
    // eSpeak's internal global buffers must never outlive it.
    _library: Library,
    root: PathBuf,
    to_phonemes: ToPhonemes,
}

static ESPEAK: Mutex<Option<Espeak>> = Mutex::new(None);

pub fn initialize(root: &Path) -> Result<()> {
    let mut guard = ESPEAK
        .lock()
        .map_err(|_| anyhow::anyhow!("eSpeak lock was poisoned"))?;
    if let Some(existing) = guard.as_ref() {
        ensure!(
            existing.root == root,
            "One eSpeak asset directory is allowed per process"
        );
        return Ok(());
    }
    let filename = if cfg!(windows) {
        "espeak-ng.dll"
    } else if cfg!(target_os = "macos") {
        "libespeak-ng.dylib"
    } else {
        "libespeak-ng.so"
    };
    ensure!(
        root.join("espeak-ng-data").is_dir(),
        "Missing espeak-ng-data; run setup.ps1 first"
    );
    let data_directory = CString::new(root.join("espeak-ng-data").to_string_lossy().as_bytes())?;
    // SAFETY: Explicitly load the local native library with C ABI signatures
    // from speak_lib.h. Strings stay alive during the calls. No audio callbacks
    // are installed. The library is retained in the process-wide mutex.
    unsafe {
        let library =
            Library::new(root.join(filename)).context("Could not load eSpeak NG; run setup.ps1")?;
        let initialize: Initialize = *library.get(b"espeak_Initialize\0")?;
        let set_voice: SetVoice = *library.get(b"espeak_SetVoiceByName\0")?;
        let to_phonemes: ToPhonemes = *library.get(b"espeak_TextToPhonemes\0")?;
        ensure!(
            initialize(2, 0, data_directory.as_ptr(), 0x8000) > 0,
            "eSpeak initialization failed"
        );
        ensure!(
            set_voice(c"en-us".as_ptr()) == 0,
            "eSpeak English voice was not found"
        );
        *guard = Some(Espeak {
            _library: library,
            root: root.to_owned(),
            to_phonemes,
        });
    }
    Ok(())
}

pub fn phonemize(text: &str) -> Result<String> {
    let guard = ESPEAK
        .lock()
        .map_err(|_| anyhow::anyhow!("eSpeak lock was poisoned"))?;
    let api = guard.as_ref().context("eSpeak is not initialized")?;
    let mut output = String::new();
    let mut segment = String::new();
    // Preserve punctuation explicitly, like the upstream Python phonemizer.
    for c in text.chars() {
        if crate::text::punctuation(c) {
            output.push_str(&translate(api, &segment)?);
            segment.clear();
            output.push(c);
        } else {
            segment.push(c);
        }
    }
    output.push_str(&translate(api, &segment)?);
    Ok(output)
}

fn translate(api: &Espeak, text: &str) -> Result<String> {
    if text.trim().is_empty() {
        return Ok(text.to_owned());
    }
    let input = CString::new(text).context("Text contains an embedded NUL")?;
    let mut pointer = input.as_ptr().cast::<c_void>();
    let mut parts = Vec::new();
    // eSpeak consumes one clause at a time and eventually nulls the pointer.
    // Bound the iterations defensively if an incompatible library is supplied.
    for _ in 0..text.len() + 2 {
        if pointer.is_null() {
            return Ok(parts.join(" ").replace('_', ""));
        }
        let previous = pointer;
        // SAFETY: pointer references a NUL-terminated UTF-8 CString alive for
        // the loop. Copy the library-owned result before the next FFI call.
        unsafe {
            let result = (api.to_phonemes)(&mut pointer, 1, (('_' as c_int) << 8) | 2);
            if !result.is_null() {
                parts.push(
                    CStr::from_ptr(result)
                        .to_str()
                        .context("Invalid eSpeak UTF-8")?
                        .to_owned(),
                );
            }
        }
        if pointer == previous {
            bail!("eSpeak did not consume its input");
        }
    }
    bail!("eSpeak exceeded the clause limit")
}
