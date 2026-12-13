#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
use std::{path::PathBuf, sync::Arc};
use studio_core::{
    domain::{Project, Settings, Timeline},
    service::Service,
    storage::{Job, Summary},
};
use tauri::{Manager, State};
type AppState = Arc<Service>;
type Reply<T> = Result<T, String>;
#[tauri::command]
fn studio_preferences_get(state: State<'_, AppState>) -> Reply<Settings> {
    state.preferences().map_err(|e| e.to_string())
}
#[tauri::command]
fn studio_preferences_save(
    state: State<'_, AppState>,
    settings: Settings,
    project_id: Option<String>,
) -> Reply<Option<Project>> {
    state
        .save_preferences(settings, project_id.as_deref())
        .map_err(|e| e.to_string())
}
#[tauri::command]
fn project_trash(state: State<'_, AppState>, id: String) -> Reply<()> {
    state.trash_project(&id, false).map_err(|e| e.to_string())
}
#[tauri::command]
fn project_restore(state: State<'_, AppState>, id: String) -> Reply<()> {
    state.trash_project(&id, true).map_err(|e| e.to_string())
}
#[tauri::command]
fn project_trashed(state: State<'_, AppState>) -> Reply<Vec<Summary>> {
    state.store.trashed().map_err(|e| e.to_string())
}
#[tauri::command]
fn ai_settings_get(state: State<'_, AppState>) -> Reply<studio_core::ai_settings::SettingsView> {
    studio_core::ai_settings::get(&state.store.root).map_err(|e| format!("{e:#}"))
}
#[tauri::command]
fn ai_settings_save(
    state: State<'_, AppState>,
    config: studio_core::ai_settings::AiSettings,
    secret: String,
) -> Reply<studio_core::ai_settings::SettingsView> {
    state.idle().map_err(|e| e.to_string())?;
    studio_core::ai_settings::save(&state.store.root, config, &secret).map_err(|e| format!("{e:#}"))
}
#[tauri::command]
async fn ai_settings_test(
    state: State<'_, AppState>,
) -> Reply<studio_core::ai_settings::SettingsView> {
    state.idle().map_err(|e| e.to_string())?;
    let root = state.store.root.clone();
    tauri::async_runtime::spawn_blocking(move || {
        studio_core::ai_settings::verify(&root).map_err(|e| format!("{e:#}"))
    })
    .await
    .map_err(|e| e.to_string())?
}
#[tauri::command]
async fn ai_vision_models(
    config: studio_core::ai_settings::AiSettings,
    secret: String,
) -> Reply<Vec<studio_core::vision::Model>> {
    tauri::async_runtime::spawn_blocking(move || {
        studio_core::vision::models_with_secret(
            &config,
            if secret.is_empty() {
                None
            } else {
                Some(secret.as_str())
            },
        )
        .map_err(|e| format!("{e:#}"))
    })
    .await
    .map_err(|e| e.to_string())?
}
#[tauri::command]
fn converter_status(state: State<'_, AppState>) -> studio_core::converter_download::Status {
    studio_core::converter_download::status(state.runtime.converter().is_some())
}
#[tauri::command]
fn converter_download() -> Reply<()> {
    studio_core::converter_download::start().map_err(|e| format!("{e:#}"))
}
#[tauri::command]
fn converter_download_cancel() {
    studio_core::converter_download::cancel();
}
#[tauri::command]
fn local_model_status() -> studio_core::local_engine::Status {
    studio_core::local_engine::status()
}
#[tauri::command]
fn local_model_download() -> Reply<()> {
    studio_core::local_engine::start_download().map_err(|e| format!("{e:#}"))
}
#[tauri::command]
fn local_model_cancel() {
    studio_core::local_engine::cancel_download();
}
#[tauri::command]
fn open_video_folder(state: State<'_, AppState>, id: String) -> Reply<()> {
    let p = state.store.load(&id).map_err(|e| e.to_string())?;
    let path = PathBuf::from(p.last_export.ok_or("No video exported yet")?);
    let folder = path.parent().ok_or("Export folder missing")?;
    studio_core::process::command("explorer.exe")
        .arg(folder)
        .spawn()
        .map_err(|e| e.to_string())?;
    Ok(())
}
#[tauri::command]
fn converter_set(state: State<'_, AppState>, path: String) -> Reply<()> {
    state.configure_converter(&path).map_err(|e| e.to_string())
}
#[tauri::command]
fn visual_reset(state: State<'_, AppState>, id: String, slide_id: String) -> Reply<Project> {
    state
        .reset_visuals(&id, &slide_id)
        .map_err(|e| e.to_string())
}
#[tauri::command]
fn project_list(state: State<'_, AppState>) -> Reply<Vec<Summary>> {
    state.store.list().map_err(|e| e.to_string())
}
#[tauri::command]
fn project_create(state: State<'_, AppState>, title: String) -> Reply<Project> {
    state
        .idle()
        .and_then(|_| state.store.create(&title))
        .map_err(|e| e.to_string())
}
#[tauri::command]
fn project_open(state: State<'_, AppState>, id: String) -> Reply<Project> {
    state.store.load(&id).map_err(|e| e.to_string())
}
#[tauri::command]
fn project_directory(state: State<'_, AppState>, id: String) -> Reply<String> {
    state
        .store
        .project_dir(&id)
        .map(|p| {
            studio_core::process::native_path(&p)
                .to_string_lossy()
                .into_owned()
        })
        .map_err(|e| e.to_string())
}
#[tauri::command]
fn narration_update(
    state: State<'_, AppState>,
    id: String,
    slide_id: String,
    text: String,
    effect: String,
) -> Reply<Project> {
    state
        .update(&id, &slide_id, &text, &effect)
        .map_err(|e| e.to_string())
}
#[tauri::command]
fn project_settings(state: State<'_, AppState>, id: String, settings: Settings) -> Reply<Project> {
    state.settings(&id, settings).map_err(|e| e.to_string())
}
#[tauri::command]
fn job_start(
    state: State<'_, AppState>,
    id: String,
    kind: String,
    argument: String,
) -> Reply<String> {
    state
        .inner()
        .start(id, kind, argument)
        .map_err(|e| e.to_string())
}
#[tauri::command]
fn job_get(state: State<'_, AppState>, id: String) -> Reply<Job> {
    state.store.job(&id).map_err(|e| e.to_string())
}
#[tauri::command]
fn job_cancel(state: State<'_, AppState>, id: String) -> Reply<()> {
    state.cancel(&id).map_err(|e| e.to_string())
}
#[tauri::command]
async fn timeline_compile(state: State<'_, AppState>, id: String) -> Reply<Timeline> {
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || state.compile(&id).map_err(|e| e.to_string()))
        .await
        .map_err(|e| e.to_string())?
}
#[tauri::command]
fn ai_key_set(provider: String, secret: String) -> Reply<()> {
    studio_core::ai::key_set(&provider, &secret).map_err(|e| e.to_string())
}
#[tauri::command]
fn ai_key_status(provider: String) -> Reply<bool> {
    studio_core::ai::key_status(&provider).map_err(|e| e.to_string())
}
#[tauri::command]
fn ai_key_delete(provider: String) -> Reply<()> {
    studio_core::ai::key_delete(&provider).map_err(|e| e.to_string())
}
#[tauri::command]
async fn ai_models() -> Reply<Vec<String>> {
    tauri::async_runtime::spawn_blocking(|| studio_core::ai::models().map_err(|e| e.to_string()))
        .await
        .map_err(|e| e.to_string())?
}
#[tauri::command]
async fn ai_test(provider: String, model: String) -> Reply<String> {
    tauri::async_runtime::spawn_blocking(move || {
        studio_core::ai::test(&provider, &model).map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}
#[tauri::command]
fn diagnostics(state: State<'_, AppState>) -> serde_json::Value {
    let r = &state.runtime.resources;
    let model_ready = [
        "config.json",
        "kitten_tts_mini_v0_8.onnx",
        "voices.npz",
        "espeak-ng.dll",
        "onnxruntime.dll",
    ]
    .iter()
    .all(|p| r.join("models/mini").join(p).is_file());
    serde_json::json!({"version":"0.1.0","model_ready":model_ready,"converter":state.runtime.converter().map(|p|p.to_string_lossy().into_owned()),"renderer_ready":r.join("worker/worker.cjs").is_file()&&r.join("runtime/node.exe").is_file()&&r.join("runtime/chrome/chrome-headless-shell.exe").is_file(),"resources":r.to_string_lossy()})
}
#[tauri::command]
fn open_project_folder(state: State<'_, AppState>, id: String) -> Reply<()> {
    let dir = state.store.project_dir(&id).map_err(|e| e.to_string())?;
    studio_core::process::command("explorer.exe")
        .arg(studio_core::process::native_path(&dir))
        .spawn()
        .map_err(|e| e.to_string())?;
    Ok(())
}
#[tauri::command]
async fn spike_export(app: tauri::AppHandle, state: State<'_, AppState>) -> Reply<String> {
    state.idle().map_err(|e| e.to_string())?;
    let runtime = state.runtime.clone();
    let root = app
        .path()
        .app_local_data_dir()
        .map_err(|e| e.to_string())?
        .join("feasibility");
    tauri::async_runtime::spawn_blocking(move || {
        std::fs::create_dir_all(&root).map_err(|e| e.to_string())?;
        let output = root.join("ten-seconds.mp4");
        studio_core::feasibility::demo(
            &runtime,
            &root.join("project"),
            &output,
            &std::sync::atomic::AtomicBool::new(false),
        )
        .map_err(|e| e.to_string())?;
        Ok(format!("Verified 1080p/30fps MP4: {}", output.display()))
    })
    .await
    .map_err(|e| e.to_string())?
}
fn main() {
    tauri::Builder::default().plugin(tauri_plugin_single_instance::init(|app,_,_|{if let Some(window)=app.get_webview_window("main"){let _=window.set_focus();}})).plugin(tauri_plugin_dialog::init()).setup(|app|{
        let resource_dir=if cfg!(debug_assertions){PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../resources")}else{app.path().resource_dir()?.join("resources")};
        let resources=studio_core::process::native_path(&resource_dir);
        let is_smoke=std::env::args().any(|a|a=="--packaged-smoke");
        // PPT2VID_DATA_DIR keeps projects, settings and models in a separate folder (for tests and demos).
        let data_root=match std::env::var_os("PPT2VID_DATA_DIR"){Some(dir) if !dir.is_empty()=>PathBuf::from(dir),_=>app.path().app_local_data_dir()?};
        let root=if is_smoke{data_root.join("smoke-test")}else{data_root};
        if std::env::var_os("PPT2VID_DATA_DIR").is_some_and(|d|!d.is_empty()){
            // The webview may only read slide images from the standard data folder; allow the override folder too.
            let scope=app.asset_protocol_scope();
            for sub in ["projects","previews"]{let _=std::fs::create_dir_all(root.join(sub));let _=scope.allow_directory(root.join(sub),true);}
        }
        let service=Service::new(root.clone(),resources)?;
        if is_smoke{
            let handle=app.handle().clone();let runtime=service.runtime.clone();
            std::thread::spawn(move||{let work=root.join("feasibility");let _=std::fs::create_dir_all(&work);let result=studio_core::feasibility::demo(&runtime,&work.join("project"),&work.join("ten-seconds.mp4"),&std::sync::atomic::AtomicBool::new(false));let report=match &result{Ok(())=>serde_json::json!({"passed":true,"output":work.join("ten-seconds.mp4"),"resources":runtime.resources}),Err(e)=>serde_json::json!({"passed":false,"error":e.to_string()})};let _=std::fs::write(work.join("packaged-smoke.json"),serde_json::to_vec_pretty(&report).unwrap());handle.exit(if result.is_ok(){0}else{1});});
        }
        app.manage(service);Ok(())
    }).invoke_handler(tauri::generate_handler![studio_preferences_get,studio_preferences_save,project_trash,project_restore,project_trashed,ai_settings_get,ai_settings_save,ai_settings_test,ai_vision_models,converter_status,converter_download,converter_download_cancel,local_model_status,local_model_download,local_model_cancel,open_video_folder,project_list,project_create,project_open,project_directory,narration_update,project_settings,job_start,job_get,job_cancel,timeline_compile,ai_key_set,ai_key_status,ai_key_delete,ai_test,ai_models,diagnostics,converter_set,visual_reset,open_project_folder,spike_export]).build(tauri::generate_context!()).expect("Unable to start PPT2Vid Studio").run(|_app,event|{if let tauri::RunEvent::Exit=event{studio_core::local_engine::shutdown();}});
}
