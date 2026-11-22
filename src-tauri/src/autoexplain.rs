//! Explain any app. After menu discovery finds shortcuts for an app that has no bundled
//! explanation pack (any app key not in BUNDLED, e.g. "paint" or "exe:obsidian.exe"), ask a language model to write plain-English
//! "best guess" explanations from the menu names alone.
//!
//! - Opt-in: only when settings.ai_explain is on.
//! - Local first: the default model server is LM Studio on this PC (http://localhost:1234/v1),
//!   so nothing leaves the machine. %APPDATA%\KeyGlass\ai.json can point at another
//!   OpenAI-compatible server; its API key is read from an environment variable, never stored.
//! - Output: %APPDATA%\KeyGlass\explain\<key>.json, status "ai-guess" (the guide labels these).
//!   Bundled, doc-checked packs always win over these in the frontend, so when an app later gets
//!   an official-docs pack (tools/doc_author.py) its guesses are replaced automatically.
//! - HTTP goes through Windows' built-in curl.exe, so KeyGlass needs no HTTP library.
use keyglass_core::library::Function;
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex};
use std::time::Duration;

pub const TOPICS: [&str; 10] = [
    "Files & saving", "Undo, copy & paste", "Picking things", "Looking around", "Drawing",
    "Changing shapes", "Text & notes", "Layers & settings", "Measuring & checking", "Other",
];
const BATCH: usize = 20;
/// Apps that ship an explanation pack (packs/explain/<key>.json) - no guessing for those.
/// Kept in step with the folder by the test `bundled_list_matches_the_packs_folder`.
pub const BUNDLED: [&str; 3] = ["autocad", "photoshop", "rhino"];

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AiConfig {
    /// OpenAI-compatible base URL, e.g. "http://localhost:1234/v1" (LM Studio) or "https://openrouter.ai/api/v1".
    pub endpoint: String,
    /// Model id. Empty = the first model the server lists.
    pub model: String,
    /// Name of the environment variable that holds the API key (none needed for LM Studio).
    pub api_key_env: Option<String>,
    pub timeout_secs: u64,
}

impl Default for AiConfig {
    fn default() -> Self {
        AiConfig { endpoint: "http://localhost:1234/v1".into(), model: String::new(), api_key_env: None, timeout_secs: 300 }
    }
}

fn keyglass_dir() -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(|a| PathBuf::from(a).join("KeyGlass"))
}

pub fn load_config() -> AiConfig {
    keyglass_dir()
        .and_then(|d| std::fs::read_to_string(d.join("ai.json")).ok())
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

/// "exe:notepad.exe" -> "exe_notepad.exe.json" (same as explainFileName() in src/explainfiles.ts).
pub fn file_name(key: &str) -> String {
    format!("{}.json", key.replace(':', "_"))
}

pub fn file_path(key: &str) -> Option<PathBuf> {
    keyglass_dir().map(|d| d.join("explain").join(file_name(key)))
}

/// Same as explainId() in src/plain.ts.
pub fn explain_id(command: &str) -> String {
    command
        .split_whitespace()
        .map(|w| w.trim_start_matches(['*', '_', '!', '\'', '-']))
        .filter(|w| !w.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Item {
    pub id: String,
    pub menu_path: String,
    pub shortcut: String,
}

/// One item per distinct command, skipping ones the file already explains (or a human fixed).
pub fn items_to_explain(functions: &[Function], existing: &Value) -> Vec<Item> {
    let mut seen = HashSet::new();
    let entries = existing.get("entries");
    functions
        .iter()
        .filter_map(|f| {
            let id = explain_id(&f.command);
            if id.is_empty() || !seen.insert(id.clone()) || entries.and_then(|e| e.get(&id)).is_some() {
                return None;
            }
            let shortcut = f.triggers.first().map(|t| t.keys.clone()).unwrap_or_default();
            Some(Item { id, menu_path: f.menu_path.clone().unwrap_or_else(|| f.command.clone()), shortcut })
        })
        .collect()
}

pub fn system_prompt(app_name: &str) -> String {
    format!(
        "You write the explanations in KeyGlass, a shortcut guide for complete beginners (\"For Dummies\", but modern and calm).\n\
         You get menu items read from the program's own menus: the menu path and its shortcut. There is no documentation, \
         so explain only what a menu item with that name does in this kind of program. Every item really exists in this program and does what its name says (it was read from the program's own menus), so never say the program can't do it. Use the plainest words. If the name is \
         ambiguous or program-specific, keep it general and set \"unsure\": true. Never invent extra shortcuts or options.\n\
         The program is: {app_name}.\n\
         Reply with strict JSON only: {{\"items\":[{{\"id\",\"title\",\"plain\",\"topic\",\"unsure\"}}]}}\n\
         - id: copy it exactly. title: at most 40 characters, starts with a verb (\"Save your file\").\n\
         - plain: ONE sentence, at most 20 words. topic: one of {}.",
        TOPICS.join(", ")
    )
}

/// Pull the JSON object out of a model reply (tolerates <think> blocks and ``` fences).
pub fn parse_reply(text: &str, items: &[Item]) -> BTreeMap<String, Value> {
    let text = match text.rfind("</think>") {
        Some(i) => &text[i + 8..],
        None => text,
    };
    let (Some(a), Some(b)) = (text.find('{'), text.rfind('}')) else { return BTreeMap::new() };
    let Ok(v) = serde_json::from_str::<Value>(&text[a..=b]) else { return BTreeMap::new() };
    let wanted: BTreeMap<&str, &Item> = items.iter().map(|i| (i.id.as_str(), i)).collect();
    let mut out = BTreeMap::new();
    for it in v.get("items").and_then(Value::as_array).into_iter().flatten() {
        let s = |k: &str| it.get(k).and_then(Value::as_str).map(str::trim).unwrap_or("");
        let Some(item) = wanted.get(s("id")) else { continue };
        let (title, plain) = (s("title"), s("plain"));
        if title.is_empty() || plain.is_empty() {
            continue;
        }
        let topic = if TOPICS.contains(&s("topic")) { s("topic") } else { "Other" };
        let unsure = it.get("unsure").and_then(Value::as_bool).unwrap_or(false);
        out.insert(
            item.id.clone(),
            json!({
                "title": title.chars().take(60).collect::<String>(),
                "plain": plain,
                "topic": topic,
                "steps": [],
                "tip": "",
                "kind": "command",
                "basis": "menu",
                "source": format!("menu: {}", item.menu_path),
                "issue": if unsure { "Written from the menu name only; no documentation. Unsure." } else { "Written from the menu name only; no documentation." },
                "status": "ai-guess",
            }),
        );
    }
    out
}

/// Add new entries to an explanation file value, never replacing existing ones.
pub fn merge(existing: Value, key: &str, model: &str, new: BTreeMap<String, Value>) -> Value {
    let mut root = match existing {
        Value::Object(m) => m,
        _ => Map::new(),
    };
    root.entry("schema").or_insert(json!(1));
    root.insert("app".into(), json!(key));
    root.insert("generated".into(), json!("menus"));
    root.insert("writer".into(), json!(model));
    let entries = root.entry("entries").or_insert_with(|| json!({}));
    if let Value::Object(e) = entries {
        for (id, v) in new {
            e.entry(id).or_insert(v);
        }
    }
    Value::Object(root)
}

pub fn read_file(path: &Path) -> Value {
    std::fs::read_to_string(path).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or(Value::Null)
}

fn write_atomic(path: &Path, v: &Value) -> std::io::Result<()> {
    if let Some(d) = path.parent() {
        std::fs::create_dir_all(d)?;
    }
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, serde_json::to_string_pretty(v).map_err(std::io::Error::other)?)?;
    std::fs::rename(&tmp, path)
}

/// POST/GET through curl.exe (ships with Windows 10+), hidden window, body on stdin.
fn curl(url: &str, body: Option<&str>, key: Option<&str>, timeout: Duration) -> Result<String, String> {
    use std::io::Write;
    use std::process::{Command, Stdio};
    let mut cmd = Command::new("curl.exe");
    cmd.args(["-s", "-S", "--fail-with-body", "-m", &timeout.as_secs().max(1).to_string(), "-H", "Content-Type: application/json"]);
    if let Some(k) = key {
        cmd.args(["-H", &format!("Authorization: Bearer {k}")]);
    }
    if body.is_some() {
        cmd.args(["--data-binary", "@-"]);
    }
    cmd.arg(url).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW: no console flash
    }
    let mut child = cmd.spawn().map_err(|e| format!("curl.exe: {e}"))?;
    if let (Some(b), Some(mut stdin)) = (body, child.stdin.take()) {
        stdin.write_all(b.as_bytes()).map_err(|e| e.to_string())?;
    }
    let out = child.wait_with_output().map_err(|e| e.to_string())?;
    let text = String::from_utf8_lossy(&out.stdout).to_string();
    if out.status.success() {
        Ok(text)
    } else {
        Err(format!("HTTP error: {} {}", text.chars().take(200).collect::<String>(), String::from_utf8_lossy(&out.stderr).trim()))
    }
}

fn api_key(cfg: &AiConfig) -> Option<String> {
    cfg.api_key_env.as_deref().and_then(|n| std::env::var(n).ok()).filter(|k| !k.is_empty())
}

pub fn pick_model(cfg: &AiConfig) -> Result<String, String> {
    if !cfg.model.is_empty() {
        return Ok(cfg.model.clone());
    }
    let base = cfg.endpoint.trim_end_matches('/');
    // LM Studio: prefer a model that is already loaded, so we never load a big one behind the user's back.
    if let Ok(t) = curl(&format!("{}/api/v0/models", base.trim_end_matches("/v1")), None, None, Duration::from_secs(5)) {
        if let Some(id) = serde_json::from_str::<Value>(&t).ok().and_then(|v| {
            v["data"].as_array()?.iter().find(|m| m["state"] == "loaded" && m["type"] != "embeddings")?["id"].as_str().map(String::from)
        }) {
            return Ok(id);
        }
    }
    let list = curl(&format!("{base}/models"), None, api_key(cfg).as_deref(), Duration::from_secs(10))?;
    serde_json::from_str::<Value>(&list)
        .ok()
        .and_then(|v| v["data"].as_array()?.iter().find(|m| !m["id"].as_str().unwrap_or("").contains("embed"))?["id"].as_str().map(String::from))
        .ok_or_else(|| "the model server lists no models".to_string())
}

/// The reply shape, enforced by the server where supported (LM Studio, OpenRouter): the model can
/// only produce this JSON, so "thinking" models can't ramble past the token budget.
fn reply_schema() -> Value {
    json!({ "type": "json_schema", "json_schema": { "name": "explanations", "strict": true, "schema": {
        "type": "object", "additionalProperties": false, "required": ["items"],
        "properties": { "items": { "type": "array", "items": {
            "type": "object", "additionalProperties": false, "required": ["id", "title", "plain", "topic", "unsure"],
            "properties": { "id": { "type": "string" }, "title": { "type": "string" }, "plain": { "type": "string" },
                            "topic": { "type": "string", "enum": TOPICS }, "unsure": { "type": "boolean" } } } } } } } })
}

pub fn chat(cfg: &AiConfig, model: &str, system: &str, user: &str) -> Result<String, String> {
    match chat_with(cfg, model, system, user, true) {
        Err(e) if e.contains("response_format") || e.contains("json_schema") => chat_with(cfg, model, system, user, false),
        r => r,
    }
}

fn chat_with(cfg: &AiConfig, model: &str, system: &str, user: &str, schema: bool) -> Result<String, String> {
    let mut body = json!({
        "model": model,
        "temperature": 0.2,
        "max_tokens": 4000,
        // Short, simple task: switch off "thinking" (Qwen's /no_think; OpenAI-style reasoning effort).
        "messages": [{"role": "system", "content": format!("{system}\n/no_think")}, {"role": "user", "content": format!("{user}\n/no_think")}],
        "reasoning_effort": "low",
    });
    if schema {
        body["response_format"] = reply_schema();
    }
    let url = format!("{}/chat/completions", cfg.endpoint.trim_end_matches('/'));
    let reply = curl(&url, Some(&body.to_string()), api_key(cfg).as_deref(), Duration::from_secs(cfg.timeout_secs))?;
    serde_json::from_str::<Value>(&reply)
        .ok()
        .and_then(|v| {
            let m = &v["choices"][0]["message"];
            let content = m["content"].as_str().unwrap_or("").trim();
            // Thinking models on LM Studio can leave content empty and put everything in reasoning_content.
            let text = if content.is_empty() { m["reasoning_content"].as_str().or(m["reasoning"].as_str()).unwrap_or("") } else { content };
            (!text.trim().is_empty()).then(|| text.to_string())
        })
        .ok_or_else(|| format!("empty or unexpected reply: {}", reply.chars().take(200).collect::<String>()))
}

/// Explain every not-yet-explained item, saving after each batch. Returns how many were added.
pub fn explain_app(cfg: &AiConfig, path: &Path, key: &str, app_name: &str, functions: &[Function]) -> Result<usize, String> {
    let mut file = read_file(path);
    let items = items_to_explain(functions, &file);
    if items.is_empty() {
        return Ok(0);
    }
    let model = pick_model(cfg)?;
    let system = system_prompt(app_name);
    let mut added = 0;
    for batch in items.chunks(BATCH) {
        let user = json!({ "items": batch }).to_string();
        let mut reply = chat(cfg, &model, &system, &user)?;
        let mut got = parse_reply(&reply, batch);
        if got.is_empty() {
            reply = chat(cfg, &model, &system, &user)?; // models are not deterministic: one retry
            got = parse_reply(&reply, batch);
        }
        if got.is_empty() {
            return Err(format!("model reply had no usable items: {}", reply.chars().take(300).collect::<String>()));
        }
        added += got.len();
        file = merge(file, key, &model, got);
        write_atomic(path, &file).map_err(|e| e.to_string())?;
    }
    Ok(added)
}

static STARTED: LazyLock<Mutex<HashSet<String>>> = LazyLock::new(|| Mutex::new(HashSet::new()));

/// What the guide says about the local AI: last result, in plain words. ok=None: not tried yet.
#[derive(serde::Serialize, Clone, Debug, PartialEq, Default)]
pub struct AiStatus {
    pub ok: Option<bool>,
    pub message: String,
    /// Where explanations are sent ("localhost:1234"); `local` = this PC.
    pub host: String,
    pub local: bool,
}

static STATUS: LazyLock<Mutex<AiStatus>> = LazyLock::new(|| Mutex::new(AiStatus::default()));

/// "localhost:1234" from "http://localhost:1234/v1", and whether that is this PC.
pub fn endpoint_host(endpoint: &str) -> (String, bool) {
    let rest = endpoint.split("://").nth(1).unwrap_or(endpoint);
    let host = rest.split('/').next().unwrap_or(rest).to_string();
    let name = host.rsplit_once(':').map_or(host.as_str(), |(h, _)| h).trim_matches(['[', ']']);
    let local = matches!(name, "localhost" | "127.0.0.1" | "::1");
    (host, local)
}

/// An error from the model server, said so a beginner knows what to do.
pub fn friendly_error(e: &str, host: &str) -> String {
    let l = e.to_lowercase();
    if l.contains("connect") || l.contains("refused") || l.contains("timed out") || l.contains("resolve") {
        format!("KeyGlass can't reach your local AI at {host}. Start LM Studio and load a model, then open this guide again.")
    } else if l.contains("no models") {
        "LM Studio is running but no model is loaded. Load one in LM Studio, then open this guide again.".to_string()
    } else {
        format!("Your local AI had a problem: {}", e.chars().take(140).collect::<String>())
    }
}

pub fn status() -> AiStatus {
    let mut s = STATUS.lock().unwrap().clone();
    (s.host, s.local) = endpoint_host(&load_config().endpoint);
    s
}

fn set_status(app: &tauri::AppHandle, ok: bool, message: String) {
    use tauri::Emitter;
    {
        let mut s = STATUS.lock().unwrap();
        s.ok = Some(ok);
        s.message = message;
    }
    let _ = app.emit_to(crate::overlay::LABEL, "ai-status", status());
}

/// The guide opened with the AI switched on but untested: check the server once, in the background.
pub fn check_once(app: &tauri::AppHandle) {
    static CHECKED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    if !crate::settings::current().ai_explain || STATUS.lock().unwrap().ok.is_some() || CHECKED.swap(true, std::sync::atomic::Ordering::SeqCst) {
        return;
    }
    let app = app.clone();
    std::thread::spawn(move || {
        let cfg = load_config();
        let (host, _) = endpoint_host(&cfg.endpoint);
        match pick_model(&cfg) {
            Ok(_) => set_status(&app, true, String::new()),
            Err(e) => {
                crate::log(&format!("ai-explain: server check failed: {e}"));
                set_status(&app, false, friendly_error(&e, &host));
            }
        }
    });
}

/// The tray switch was just turned on: check the server now (so a problem shows at once) and
/// explain apps KeyGlass has already seen, starting with the one in front.
pub fn on_enabled(app: &tauri::AppHandle) {
    STARTED.lock().unwrap().clear();
    let app = app.clone();
    std::thread::spawn(move || {
        let cfg = load_config();
        let (host, _) = endpoint_host(&cfg.endpoint);
        match pick_model(&cfg) {
            Ok(m) => {
                crate::log(&format!("ai-explain: server ok, model {m}"));
                set_status(&app, true, String::new());
                if let Some(key) = crate::overlay::current_app() {
                    use tauri::Manager;
                    let facts = app.state::<crate::AppState>().library.lock().unwrap().discovered(&key);
                    if !facts.is_empty() {
                        maybe_start(&app, &key, facts);
                    }
                }
            }
            Err(e) => {
                crate::log(&format!("ai-explain: server check failed: {e}"));
                set_status(&app, false, friendly_error(&e, &host));
            }
        }
    });
}

/// New shortcuts arrived (menu scan): explain the ones not explained yet, even if this app ran before.
pub fn restart(app: &tauri::AppHandle, key: &str, functions: Vec<Function>) {
    STARTED.lock().unwrap().remove(key);
    maybe_start(app, key, functions);
}

/// Called after discovery found shortcuts. Never blocks; once per app key per session.
pub fn maybe_start(app: &tauri::AppHandle, key: &str, functions: Vec<Function>) {
    use tauri::Emitter;
    crate::debug(&format!("ai-explain {key}: {} facts, enabled={}", functions.len(), crate::settings::current().ai_explain));
    if BUNDLED.contains(&key) || !crate::settings::current().ai_explain || !STARTED.lock().unwrap().insert(key.to_string()) {
        return;
    }
    let (app, key) = (app.clone(), key.to_string());
    std::thread::spawn(move || {
        let Some(path) = file_path(&key) else { return };
        let name = crate::appkey::ActiveApp::from_key(&key).name;
        match explain_app(&load_config(), &path, &key, &name, &functions) {
            Ok(0) => set_status(&app, true, String::new()),
            Ok(n) => {
                set_status(&app, true, String::new());
                crate::log(&format!("ai-explain {key}: {n} new explanations"));
                let _ = app.emit_to(crate::overlay::LABEL, "explain-changed", json!({ "app": key }));
            }
            Err(e) => {
                crate::log(&format!("ai-explain {key}: {e}"));
                set_status(&app, false, friendly_error(&e, &endpoint_host(&load_config().endpoint).0));
                STARTED.lock().unwrap().remove(&key); // retry next time the app is shown
            }
        }
    });
}

/// The frontend's view: this app's guessed explanations, or null.
pub fn user_file(key: &str) -> Option<Value> {
    let v = read_file(&file_path(key)?);
    (!v.is_null()).then_some(v)
}

#[cfg(test)]
mod tests {
    use super::*;
    use keyglass_core::library::{Origin, Trigger};
    use keyglass_core::pack::BindingKind;

    fn func(cmd: &str, path: &str, keys: &str) -> Function {
        Function {
            id: cmd.to_lowercase(),
            command: cmd.into(),
            menu_path: Some(path.into()),
            triggers: vec![Trigger { kind: BindingKind::Shortcut, keys: keys.into(), origin: Origin::Discovered }],
            origin: Origin::Discovered,
            ..Function::default()
        }
    }

    #[test]
    fn endpoint_host_and_locality() {
        assert_eq!(endpoint_host("http://localhost:1234/v1"), ("localhost:1234".to_string(), true));
        assert_eq!(endpoint_host("http://127.0.0.1:8080/v1"), ("127.0.0.1:8080".to_string(), true));
        assert_eq!(endpoint_host("https://openrouter.ai/api/v1"), ("openrouter.ai".to_string(), false));
    }

    #[test]
    fn errors_are_said_plainly() {
        assert!(friendly_error("curl: (7) Failed to connect to localhost port 1234", "localhost:1234").contains("Start LM Studio"));
        assert!(friendly_error("the model server lists no models", "localhost:1234").contains("no model is loaded"));
        assert!(friendly_error("HTTP error: 500", "x").starts_with("Your local AI had a problem"));
    }

    #[test]
    fn bundled_list_matches_the_packs_folder() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../packs/explain");
        let mut names: Vec<String> = std::fs::read_dir(dir).unwrap().filter_map(|e| {
            let n = e.ok()?.file_name().into_string().ok()?;
            n.strip_suffix(".json").map(String::from)
        }).collect();
        names.retain(|n| n != crate::funclib::WINDOWS_KEY); // shared Windows basics, not an app
        names.sort();
        assert_eq!(names, BUNDLED.map(String::from).to_vec());
    }

    #[test]
    fn ids_match_the_frontend() {
        assert_eq!(explain_id("  Save   As "), "save as");
        assert_eq!(explain_id("*New..."), "new...");
        assert_eq!(file_name("exe:notepad.exe"), "exe_notepad.exe.json");
    }

    #[test]
    fn items_skip_duplicates_and_existing() {
        let f = [func("Save", "File > Save", "Ctrl+S"), func("Save", "Other > Save", "Ctrl+S"), func("Word Wrap", "Format > Word Wrap", "Alt+O, W")];
        let existing = json!({ "entries": { "word wrap": { "title": "x" } } });
        let items = items_to_explain(&f, &existing);
        assert_eq!(items, vec![Item { id: "save".into(), menu_path: "File > Save".into(), shortcut: "Ctrl+S".into() }]);
    }

    #[test]
    fn parses_messy_replies() {
        let items = vec![Item { id: "save".into(), menu_path: "File > Save".into(), shortcut: "Ctrl+S".into() }];
        let reply = "<think>hmm {not json}</think>```json\n{\"items\":[{\"id\":\"save\",\"title\":\"Save your file\",\"plain\":\"Keeps your changes.\",\"topic\":\"Files & saving\"},{\"id\":\"made-up\",\"title\":\"x\",\"plain\":\"y\"}]}\n```";
        let got = parse_reply(reply, &items);
        assert_eq!(got.len(), 1);
        assert_eq!(got["save"]["status"], "ai-guess");
        assert_eq!(got["save"]["topic"], "Files & saving");
        let bad_topic = parse_reply(r#"{"items":[{"id":"save","title":"Save","plain":"Saves.","topic":"Nope","unsure":true}]}"#, &items);
        assert_eq!(bad_topic["save"]["topic"], "Other");
        assert!(bad_topic["save"]["issue"].as_str().unwrap().contains("Unsure"));
        assert!(parse_reply("no json here", &items).is_empty());
    }

    #[test]
    fn merge_never_replaces() {
        let old = json!({ "entries": { "save": { "title": "Hand fixed", "status": "reviewed" } } });
        let mut new = BTreeMap::new();
        new.insert("save".to_string(), json!({ "title": "Model" }));
        new.insert("open".to_string(), json!({ "title": "Open a file" }));
        let m = merge(old, "exe:x.exe", "m", new);
        assert_eq!(m["entries"]["save"]["title"], "Hand fixed");
        assert_eq!(m["entries"]["open"]["title"], "Open a file");
        assert_eq!(m["app"], "exe:x.exe");
    }

    /// Real model, real HTTP: KG_LIVE_ENDPOINT=http://localhost:1234/v1 KG_LIVE_MODEL=qwen3.5-9b cargo test live_model -- --ignored --nocapture
    #[test]
    #[ignore]
    fn live_model() {
        let cfg = AiConfig {
            endpoint: std::env::var("KG_LIVE_ENDPOINT").unwrap_or_else(|_| "http://localhost:1234/v1".into()),
            model: std::env::var("KG_LIVE_MODEL").unwrap_or_default(),
            api_key_env: std::env::var("KG_LIVE_KEY_ENV").ok(),
            timeout_secs: 600,
        };
        let f: Vec<Function> = [("New", "File > New", "Ctrl+N"), ("Save As...", "File > Save As...", "Ctrl+Shift+S"), ("Find Next", "Edit > Find Next", "F3"),
            ("Replace...", "Edit > Replace...", "Ctrl+H"), ("Go To...", "Edit > Go To...", "Ctrl+G"), ("Time/Date", "Edit > Time/Date", "F5"),
            ("Word Wrap", "Format > Word Wrap", "Alt+O, W"), ("Zoom In", "View > Zoom > Zoom In", "Ctrl+Plus"),
            ("Bold", "Bold", "Ctrl+B"), ("Italic", "Italic", "Ctrl+I")]
            .iter().map(|(c, p, k)| func(c, p, k)).collect();
        if std::env::var("KG_LIVE_RAW").is_ok() {
            let m = pick_model(&cfg).unwrap();
            let items = items_to_explain(&f, &Value::Null);
            let t = std::time::Instant::now();
            let raw = chat(&cfg, &m, &system_prompt("Notepad"), &json!({ "items": items }).to_string());
            let raw = raw.unwrap(); std::fs::write(std::env::temp_dir().join("kg-live-raw.txt"), &raw).unwrap(); println!("model={m} {:.1}s parsed={}", t.elapsed().as_secs_f32(), parse_reply(&raw, &items).len());
            return;
        }
        let path = std::env::temp_dir().join("kg-live").join("exe_notepad.exe.json");
        let _ = std::fs::remove_file(&path);
        let t = std::time::Instant::now();
        let n = explain_app(&cfg, &path, "exe:notepad.exe", "Notepad", &f).unwrap();
        println!("{n}/{} explained in {:.1}s\n{}", f.len(), t.elapsed().as_secs_f32(), serde_json::to_string_pretty(&read_file(&path)).unwrap());
        assert!(n >= f.len() - 1);
        let text = serde_json::to_string(&read_file(&path)).unwrap().to_lowercase();
        assert!(!text.contains("not support") && !text.contains("doesn't support") && !text.contains("cannot"), "a guess denies a real menu item");
    }

    /// Full HTTP round trip through curl.exe against a tiny fake model server on localhost.
    #[test]
    fn explains_through_a_fake_server() {
        use std::io::{Read, Write};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let server = std::thread::spawn(move || {
            let mut bodies = vec![];
            for _ in 0..3 {
                let (mut s, _) = listener.accept().unwrap();
                let mut buf = vec![0u8; 65536];
                let mut req = String::new();
                loop {
                    let n = s.read(&mut buf).unwrap();
                    req.push_str(&String::from_utf8_lossy(&buf[..n]));
                    if let Some(h) = req.find("\r\n\r\n") {
                        let len = req[..h].lines().find_map(|l| l.to_lowercase().strip_prefix("content-length:").map(|v| v.trim().parse::<usize>().unwrap())).unwrap_or(0);
                        if req.len() >= h + 4 + len { break; }
                    }
                    if n == 0 { break; }
                }
                let reply = if req.starts_with("GET /api/v0/models") {
                    json!({ "data": [] }).to_string() // LM Studio-style list with nothing loaded
                } else if req.starts_with("GET /v1/models") {
                    json!({ "data": [{ "id": "fake-model" }] }).to_string()
                } else {
                    let content = r#"{"items":[{"id":"save","title":"Save your file","plain":"Keeps your changes on disk.","topic":"Files & saving"}]}"#;
                    json!({ "choices": [{ "message": { "content": content } }] }).to_string()
                };
                bodies.push(req);
                let _ = write!(s, "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", reply.len(), reply);
            }
            bodies
        });
        let dir = std::env::temp_dir().join(format!("kg-autoexplain-{port}"));
        let path = dir.join("exe_notepad.exe.json");
        let cfg = AiConfig { endpoint: format!("http://127.0.0.1:{port}/v1"), ..AiConfig::default() };
        let n = explain_app(&cfg, &path, "exe:notepad.exe", "Notepad", &[func("Save", "File > Save", "Ctrl+S")]).unwrap();
        assert_eq!(n, 1);
        let saved = read_file(&path);
        assert_eq!(saved["entries"]["save"]["title"], "Save your file");
        assert_eq!(saved["writer"], "fake-model");
        let reqs = server.join().unwrap();
        assert!(reqs[2].contains("\"model\":\"fake-model\"") && reqs[2].contains("File > Save") && reqs[2].contains("json_schema"));
        // second run: nothing left to explain, no server needed
        assert_eq!(explain_app(&cfg, &path, "exe:notepad.exe", "Notepad", &[func("Save", "File > Save", "Ctrl+S")]).unwrap(), 0);
        let _ = std::fs::remove_dir_all(dir);
    }
}
