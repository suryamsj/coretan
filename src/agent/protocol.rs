//! Pesan MCP. Versi 2026-07-28 menitipkan versinya di tiap permintaan; yang sebelumnya kenalan
//! dulu lewat `initialize`. Dua-duanya dilayani, karena agent yang beredar masih campur.
use super::{Reply, tools};
use serde_json::{Value, json};

pub const MODERN: &str = "2026-07-28";
/// Terbaru di depan.
const LEGACY: &[&str] = &["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"];
const VERSION_KEY: &str = "io.modelcontextprotocol/protocolVersion";
/// Daftar alatnya cuma berubah kalau Coretan diperbarui.
const FRESH_MS: u64 = 60 * 60 * 1000;

const PARSE: i32 = -32700;
const INVALID: i32 = -32600;
const NO_METHOD: i32 = -32601;
const BAD_PARAMS: i32 = -32602;
const BAD_VERSION: i32 = -32022;

struct Failure(i32, String, Option<Value>);

fn failure(code: i32, text: impl Into<String>) -> Failure {
    Failure(code, text.into(), None)
}

fn about() -> Value {
    json!({ "name": "coretan", "title": "Coretan", "version": env!("CARGO_PKG_VERSION") })
}

/// Jawaban untuk satu pesan. `None` = pemberitahuan, yang nggak dijawab.
pub fn answer(line: &str, call: impl FnOnce(&str, Value) -> Reply) -> Option<String> {
    let reply = |id: Value, r: Result<Value, Failure>| {
        let mut out = json!({ "jsonrpc": "2.0", "id": id });
        match r {
            Ok(v) => out["result"] = v,
            Err(Failure(code, message, data)) => {
                out["error"] = json!({ "code": code, "message": message });
                if let Some(data) = data {
                    out["error"]["data"] = data;
                }
            }
        }
        Some(out.to_string())
    };
    let Ok(message) = serde_json::from_str::<Value>(line) else {
        return reply(Value::Null, Err(failure(PARSE, "This line is not valid JSON.")));
    };
    let Some(method) = message.get("method").and_then(Value::as_str) else {
        // Jawaban untuk permintaan yang nggak pernah kita kirim: abaikan.
        let stray = message.get("result").is_some() || message.get("error").is_some();
        return if stray { None } else { reply(Value::Null, Err(failure(INVALID, "Expected a method."))) };
    };
    let id = message.get("id")?.clone();
    let params = message.get("params").cloned().unwrap_or(Value::Null);
    reply(id, handle(method, &params, call))
}

fn handle(method: &str, params: &Value, call: impl FnOnce(&str, Value) -> Reply) -> Result<Value, Failure> {
    let asked = params.get("_meta").and_then(|m| m.get(VERSION_KEY)).and_then(Value::as_str);
    if let Some(v) = asked
        && v != MODERN
        && !LEGACY.contains(&v)
    {
        let data = json!({ "supported": [MODERN], "requested": v });
        return Err(Failure(BAD_VERSION, format!("Protocol version {v} is not supported."), Some(data)));
    }
    let modern = asked == Some(MODERN);
    // Kolom yang baru ada di versi modern.
    let dress = |mut v: Value, lasting: bool| {
        if modern {
            v["resultType"] = "complete".into();
            if lasting {
                v["ttlMs"] = FRESH_MS.into();
                v["cacheScope"] = "public".into();
            }
        }
        v
    };
    match method {
        "server/discover" => Ok(json!({
            "resultType": "complete",
            "supportedVersions": [MODERN],
            "capabilities": { "tools": {} },
            "instructions": tools::GUIDE,
            "ttlMs": FRESH_MS,
            "cacheScope": "public",
            "_meta": { "io.modelcontextprotocol/serverInfo": about() },
        })),
        "initialize" => {
            let wanted = params.get("protocolVersion").and_then(Value::as_str).unwrap_or_default();
            let version = LEGACY.iter().find(|v| **v == wanted).unwrap_or(&LEGACY[0]);
            Ok(json!({
                "protocolVersion": version,
                "capabilities": { "tools": {} },
                "serverInfo": about(),
                "instructions": tools::GUIDE,
            }))
        }
        "ping" => Ok(dress(json!({}), false)),
        "tools/list" => Ok(dress(json!({ "tools": tools::list() }), true)),
        "tools/call" => {
            let name = params.get("name").and_then(Value::as_str).unwrap_or_default();
            if !tools::exists(name) {
                return Err(failure(BAD_PARAMS, format!("Unknown tool: {name}")));
            }
            let args = params.get("arguments").filter(|a| !a.is_null()).cloned();
            let r = call(name, args.unwrap_or_else(|| json!({})));
            Ok(dress(json!({ "content": r.content, "isError": r.failed }), false))
        }
        _ => Err(failure(NO_METHOD, format!("Unknown method: {method}"))),
    }
}
