use std::sync::{Arc, OnceLock};

use jni::objects::{GlobalRef, JClass, JObject, JString, JValue};
use jni::sys::{jint, jstring};
use jni::JNIEnv;
use serde::{Deserialize, Serialize};
use tokio::runtime::Runtime;

use omnimind_core::{
    AddCustomModelInput, OmniMindEngine, RoutingSettings, SaveApiKeyInput, SendChatRequest,
    UpdateModelBudgetInput,
};

struct AppState {
    runtime: Runtime,
    engine: Arc<OmniMindEngine>,
}

static STATE: OnceLock<std::sync::RwLock<Option<AppState>>> = OnceLock::new();

fn state_lock() -> &'static std::sync::RwLock<Option<AppState>> {
    STATE.get_or_init(|| std::sync::RwLock::new(None))
}

#[derive(Serialize)]
struct FfiEnvelope<T: Serialize> {
    ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    data: Option<T>,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<String>,
}

fn ok_json<T: Serialize>(data: T) -> String {
    serde_json::to_string(&FfiEnvelope {
        ok: true,
        data: Some(data),
        error: None,
    })
    .unwrap_or_else(|e| err_json(e.to_string()))
}

fn err_json(msg: impl Into<String>) -> String {
    serde_json::to_string(&FfiEnvelope::<()> {
        ok: false,
        data: None,
        error: Some(msg.into()),
    })
    .unwrap_or_else(|_| "{\"ok\":false,\"error\":\"serialization error\"}".to_string())
}

fn get_string(env: &mut JNIEnv, s: JString) -> Result<String, String> {
    env.get_string(&s)
        .map(|js| js.into())
        .map_err(|e| format!("Invalid JNI string: {e}"))
}

fn to_jstring(env: &mut JNIEnv, s: &str) -> jstring {
    env.new_string(s)
        .expect("Failed to allocate Java string")
        .into_raw()
}

fn with_engine<F, T>(f: F) -> String
where
    F: FnOnce(&Runtime, &Arc<OmniMindEngine>) -> omnimind_core::Result<T>,
    T: Serialize,
{
    let guard = state_lock().read().expect("state lock poisoned");
    let Some(state) = guard.as_ref() else {
        return err_json("OmniMind engine is not initialized");
    };
    match f(&state.runtime, &state.engine) {
        Ok(v) => ok_json(v),
        Err(e) => err_json(e.to_string()),
    }
}

#[no_mangle]
pub extern "system" fn Java_com_omnimind_app_bridge_RustBridge_initEngine(
    mut env: JNIEnv,
    _cls: JClass,
    db_path: JString,
    master_key_b64: JString,
) -> jstring {
    let result = (|| -> Result<(), String> {
        let path = get_string(&mut env, db_path)?;
        let key = get_string(&mut env, master_key_b64)?;
        let runtime = Runtime::new().map_err(|e| format!("Tokio runtime init failed: {e}"))?;
        let engine = OmniMindEngine::open(&path, &key).map_err(|e| e.to_string())?;
        let mut guard = state_lock().write().expect("state lock poisoned");
        *guard = Some(AppState {
            runtime,
            engine: Arc::new(engine),
        });
        Ok(())
    })();

    let json = match result {
        Ok(()) => ok_json(true),
        Err(e) => err_json(e),
    };
    to_jstring(&mut env, &json)
}

#[no_mangle]
pub extern "system" fn Java_com_omnimind_app_bridge_RustBridge_listProvidersWithKeys(
    mut env: JNIEnv,
    _cls: JClass,
) -> jstring {
    let json = with_engine(|_, e| e.list_providers_with_keys());
    to_jstring(&mut env, &json)
}

#[no_mangle]
pub extern "system" fn Java_com_omnimind_app_bridge_RustBridge_saveApiKey(
    mut env: JNIEnv,
    _cls: JClass,
    input_json: JString,
) -> jstring {
    let json = match get_string(&mut env, input_json) {
        Ok(raw) => match serde_json::from_str::<SaveApiKeyInput>(&raw) {
            Ok(input) => with_engine(|_, e| e.save_api_key(input)),
            Err(e) => err_json(format!("Invalid input JSON: {e}")),
        },
        Err(e) => err_json(e),
    };
    to_jstring(&mut env, &json)
}

#[no_mangle]
pub extern "system" fn Java_com_omnimind_app_bridge_RustBridge_deleteApiKey(
    mut env: JNIEnv,
    _cls: JClass,
    key_id: JString,
) -> jstring {
    let json = match get_string(&mut env, key_id) {
        Ok(id) => with_engine(|_, e| e.delete_api_key(&id).map(|_| true)),
        Err(e) => err_json(e),
    };
    to_jstring(&mut env, &json)
}

#[no_mangle]
pub extern "system" fn Java_com_omnimind_app_bridge_RustBridge_testApiKey(
    mut env: JNIEnv,
    _cls: JClass,
    key_id: JString,
) -> jstring {
    let json = match get_string(&mut env, key_id) {
        Ok(id) => with_engine(|rt, e| rt.block_on(e.test_api_key(&id))),
        Err(e) => err_json(e),
    };
    to_jstring(&mut env, &json)
}

#[no_mangle]
pub extern "system" fn Java_com_omnimind_app_bridge_RustBridge_listModelsOverview(
    mut env: JNIEnv,
    _cls: JClass,
) -> jstring {
    let json = with_engine(|_, e| e.list_models_overview());
    to_jstring(&mut env, &json)
}

#[no_mangle]
pub extern "system" fn Java_com_omnimind_app_bridge_RustBridge_updateModelBudget(
    mut env: JNIEnv,
    _cls: JClass,
    input_json: JString,
) -> jstring {
    let json = match get_string(&mut env, input_json) {
        Ok(raw) => match serde_json::from_str::<UpdateModelBudgetInput>(&raw) {
            Ok(input) => with_engine(|_, e| e.update_model_budget(input).map(|_| true)),
            Err(e) => err_json(format!("Invalid input JSON: {e}")),
        },
        Err(e) => err_json(e),
    };
    to_jstring(&mut env, &json)
}

#[no_mangle]
pub extern "system" fn Java_com_omnimind_app_bridge_RustBridge_addCustomModel(
    mut env: JNIEnv,
    _cls: JClass,
    input_json: JString,
) -> jstring {
    let json = match get_string(&mut env, input_json) {
        Ok(raw) => match serde_json::from_str::<AddCustomModelInput>(&raw) {
            Ok(input) => with_engine(|_, e| e.add_custom_model(input)),
            Err(e) => err_json(format!("Invalid input JSON: {e}")),
        },
        Err(e) => err_json(e),
    };
    to_jstring(&mut env, &json)
}

#[no_mangle]
pub extern "system" fn Java_com_omnimind_app_bridge_RustBridge_syncProviderModels(
    mut env: JNIEnv,
    _cls: JClass,
    provider_id: JString,
) -> jstring {
    let json = match get_string(&mut env, provider_id) {
        Ok(pid) => with_engine(|rt, e| rt.block_on(e.sync_provider_models(&pid))),
        Err(e) => err_json(e),
    };
    to_jstring(&mut env, &json)
}

#[no_mangle]
pub extern "system" fn Java_com_omnimind_app_bridge_RustBridge_syncAllConfiguredModels(
    mut env: JNIEnv,
    _cls: JClass,
) -> jstring {
    let json = with_engine(|rt, e| rt.block_on(e.sync_all_configured_models()));
    to_jstring(&mut env, &json)
}

#[no_mangle]
pub extern "system" fn Java_com_omnimind_app_bridge_RustBridge_getRoutingConfig(
    mut env: JNIEnv,
    _cls: JClass,
) -> jstring {
    let json = with_engine(|_, e| e.get_routing_config());
    to_jstring(&mut env, &json)
}

#[no_mangle]
pub extern "system" fn Java_com_omnimind_app_bridge_RustBridge_saveRoutingSettings(
    mut env: JNIEnv,
    _cls: JClass,
    settings_json: JString,
) -> jstring {
    let json = match get_string(&mut env, settings_json) {
        Ok(raw) => match serde_json::from_str::<RoutingSettings>(&raw) {
            Ok(s) => with_engine(|_, e| e.save_routing_settings(&s).map(|_| true)),
            Err(e) => err_json(format!("Invalid settings JSON: {e}")),
        },
        Err(e) => err_json(e),
    };
    to_jstring(&mut env, &json)
}

#[derive(Deserialize)]
struct ChainItemEntry {
    model_id: String,
    enabled: bool,
}

#[no_mangle]
pub extern "system" fn Java_com_omnimind_app_bridge_RustBridge_saveFallbackChainItems(
    mut env: JNIEnv,
    _cls: JClass,
    chain_id: JString,
    items_json: JString,
) -> jstring {
    let json = match (get_string(&mut env, chain_id), get_string(&mut env, items_json)) {
        (Ok(cid), Ok(raw)) => match serde_json::from_str::<Vec<ChainItemEntry>>(&raw) {
            Ok(entries) => {
                let pairs: Vec<(String, bool)> =
                    entries.into_iter().map(|i| (i.model_id, i.enabled)).collect();
                with_engine(|_, e| e.save_fallback_chain_items(&cid, &pairs).map(|_| true))
            }
            Err(e) => err_json(format!("Invalid items JSON: {e}")),
        },
        (Err(e), _) | (_, Err(e)) => err_json(e),
    };
    to_jstring(&mut env, &json)
}

#[no_mangle]
pub extern "system" fn Java_com_omnimind_app_bridge_RustBridge_previewRoutingOrder(
    mut env: JNIEnv,
    _cls: JClass,
    chain_id: JString,
) -> jstring {
    let json = match get_string(&mut env, chain_id) {
        Ok(cid) => {
            let opt = if cid.trim().is_empty() {
                None
            } else {
                Some(cid)
            };
            with_engine(|_, e| e.preview_routing_order(opt.as_deref()))
        }
        Err(e) => err_json(e),
    };
    to_jstring(&mut env, &json)
}

#[no_mangle]
pub extern "system" fn Java_com_omnimind_app_bridge_RustBridge_createConversation(
    mut env: JNIEnv,
    _cls: JClass,
    title: JString,
) -> jstring {
    let json = match get_string(&mut env, title) {
        Ok(t) => with_engine(|_, e| e.create_conversation(&t)),
        Err(e) => err_json(e),
    };
    to_jstring(&mut env, &json)
}

#[no_mangle]
pub extern "system" fn Java_com_omnimind_app_bridge_RustBridge_listConversations(
    mut env: JNIEnv,
    _cls: JClass,
) -> jstring {
    let json = with_engine(|_, e| e.list_conversations());
    to_jstring(&mut env, &json)
}

#[no_mangle]
pub extern "system" fn Java_com_omnimind_app_bridge_RustBridge_deleteConversation(
    mut env: JNIEnv,
    _cls: JClass,
    conv_id: JString,
) -> jstring {
    let json = match get_string(&mut env, conv_id) {
        Ok(id) => with_engine(|_, e| e.delete_conversation(&id).map(|_| true)),
        Err(e) => err_json(e),
    };
    to_jstring(&mut env, &json)
}

#[no_mangle]
pub extern "system" fn Java_com_omnimind_app_bridge_RustBridge_getMessages(
    mut env: JNIEnv,
    _cls: JClass,
    conv_id: JString,
) -> jstring {
    let json = match get_string(&mut env, conv_id) {
        Ok(id) => with_engine(|_, e| e.get_messages(&id)),
        Err(e) => err_json(e),
    };
    to_jstring(&mut env, &json)
}

#[no_mangle]
pub extern "system" fn Java_com_omnimind_app_bridge_RustBridge_startChatStream(
    mut env: JNIEnv,
    _cls: JClass,
    request_json: JString,
    callback: JObject,
) -> jstring {
    let raw_req = match get_string(&mut env, request_json) {
        Ok(r) => r,
        Err(e) => return to_jstring(&mut env, &err_json(e)),
    };
    let req: SendChatRequest = match serde_json::from_str(&raw_req) {
        Ok(r) => r,
        Err(e) => return to_jstring(&mut env, &err_json(format!("Invalid chat request: {e}"))),
    };
    let vm = match env.get_java_vm() {
        Ok(vm) => vm,
        Err(e) => return to_jstring(&mut env, &err_json(format!("JavaVM unavailable: {e}"))),
    };
    let global_cb: GlobalRef = match env.new_global_ref(callback) {
        Ok(g) => g,
        Err(e) => return to_jstring(&mut env, &err_json(format!("Callback ref failed: {e}"))),
    };

    let guard = state_lock().read().expect("state lock poisoned");
    let Some(state) = guard.as_ref() else {
        return to_jstring(&mut env, &err_json("OmniMind engine is not initialized"));
    };

    let _enter = state.runtime.enter();
    let (request_id, mut rx) = state.engine.start_chat_stream(req);

    state.runtime.spawn(async move {
        while let Some(ev) = rx.recv().await {
            let Ok(payload) = serde_json::to_string(&ev) else {
                continue;
            };
            if let Ok(mut cb_env) = vm.attach_current_thread() {
                if let Ok(jpayload) = cb_env.new_string(&payload) {
                    let obj = jpayload.into();
                    let _ = cb_env.call_method(
                        global_cb.as_obj(),
                        "onEvent",
                        "(Ljava/lang/String;)V",
                        &[JValue::Object(&obj)],
                    );
                }
            }
        }
    });

    to_jstring(&mut env, &ok_json(request_id))
}

#[no_mangle]
pub extern "system" fn Java_com_omnimind_app_bridge_RustBridge_cancelRequest(
    mut env: JNIEnv,
    _cls: JClass,
    request_id: JString,
) {
    if let Ok(id) = get_string(&mut env, request_id) {
        let guard = state_lock().read().expect("state lock poisoned");
        if let Some(state) = guard.as_ref() {
            state.engine.cancel_request(&id);
        }
    }
}

#[no_mangle]
pub extern "system" fn Java_com_omnimind_app_bridge_RustBridge_getAnalysisSummary(
    mut env: JNIEnv,
    _cls: JClass,
    month_key: JString,
) -> jstring {
    let json = match get_string(&mut env, month_key) {
        Ok(m) => {
            let opt = if m.trim().is_empty() { None } else { Some(m) };
            with_engine(|_, e| e.get_analysis_summary(opt.as_deref()))
        }
        Err(e) => err_json(e),
    };
    to_jstring(&mut env, &json)
}

#[no_mangle]
pub extern "system" fn Java_com_omnimind_app_bridge_RustBridge_getRequestLogs(
    mut env: JNIEnv,
    _cls: JClass,
    limit: jint,
    offset: jint,
) -> jstring {
    let lim = limit.max(1) as usize;
    let off = offset.max(0) as usize;
    let json = with_engine(|_, e| e.get_request_logs(lim, off));
    to_jstring(&mut env, &json)
}
