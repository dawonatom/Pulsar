//! Servidor MCP de Pulsar: habla JSON-RPC por stdin/stdout (una línea por mensaje) y trabaja
//! sobre la misma carpeta de datos que la app. Se activa y se limita en Ajustes → MCP.

mod tools;

use serde_json::{Value, json};
use std::io::{BufRead, Write};
use std::path::PathBuf;

fn data_dir() -> PathBuf {
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        if a == "--dir"
            && let Some(d) = args.next()
        {
            return PathBuf::from(d);
        }
    }
    std::env::var_os("PULSAR_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(pulsar_core::Workspace::default_dir)
}

fn reply(id: &Value, result: Value) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "result": result})
}

fn error(id: &Value, code: i64, msg: &str) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "error": {"code": code, "message": msg}})
}

/// Procesa un mensaje; devuelve la respuesta (None para las notificaciones).
fn handle(dir: &std::path::Path, msg: &Value) -> Option<Value> {
    let id = msg.get("id")?.clone();
    let method = msg.get("method").and_then(Value::as_str).unwrap_or("");
    let params = msg.get("params").cloned().unwrap_or(Value::Null);
    Some(match method {
        "initialize" => reply(
            &id,
            json!({
                "protocolVersion": params
                    .get("protocolVersion")
                    .and_then(Value::as_str)
                    .unwrap_or("2024-11-05"),
                "capabilities": {"tools": {}},
                "serverInfo": {"name": "pulsar", "version": env!("CARGO_PKG_VERSION")},
                "instructions": "Pulsar is a local Notion-like workspace (pages, databases, formulas). \
            Call `pulsar_guide` first: it explains the data model, value formats and what you are allowed to do. \
            Ids are strings. Internal links look like [Title](pulsar:note/ID) or [Title](pulsar:db/ID)."
            }),
        ),
        "ping" => reply(&id, json!({})),
        "tools/list" => reply(&id, json!({"tools": tools::list()})),
        "tools/call" => {
            let name = params.get("name").and_then(Value::as_str).unwrap_or("");
            let args = params.get("arguments").cloned().unwrap_or(json!({}));
            let (text, is_error) = match tools::call(dir, name, &args) {
                Ok(t) => (t, false),
                Err(e) => (e, true),
            };
            reply(
                &id,
                json!({"content": [{"type": "text", "text": text}], "isError": is_error}),
            )
        }
        _ => error(&id, -32601, "método no soportado"),
    })
}

fn main() {
    // Mismos textos que la app: los nombres por defecto (Nombre, Estado…) salen de aquí.
    pulsar_core::i18n::register("es", include_str!("../../pulsar-app/assets/lang/es.json"));
    pulsar_core::i18n::register("en", include_str!("../../pulsar-app/assets/lang/en.json"));
    pulsar_core::i18n::set_language("");
    let dir = data_dir();
    let stdin = std::io::stdin();
    let mut out = std::io::stdout().lock();
    for line in stdin.lock().lines() {
        let Ok(line) = line else { break };
        if line.trim().is_empty() {
            continue;
        }
        let resp = match serde_json::from_str::<Value>(&line) {
            Ok(v) => handle(&dir, &v),
            Err(_) => Some(error(&Value::Null, -32700, "JSON no válido")),
        };
        if let Some(r) = resp {
            let _ = writeln!(out, "{r}");
            let _ = out.flush();
        }
    }
}
