//! MCP: pesannya, sambungan lokalnya, dan yang boleh dilakukan agent di kanvas.
use super::*;
use crate::agent::{Reply, link, protocol, tools};
use crate::app::{Dialog, Tab};
use crate::command::Command;
use crate::platform::versions::{Versions, Why};
use serde_json::{Value, json};

fn ask(message: Value) -> Value {
    let echo = |tool: &str, args: Value| Reply::text(format!("{tool} {args}"));
    serde_json::from_str(&protocol::answer(&message.to_string(), echo).unwrap()).unwrap()
}

fn modern(method: &str, mut params: Value) -> Value {
    params["_meta"] = json!({ "io.modelcontextprotocol/protocolVersion": protocol::MODERN });
    ask(json!({ "jsonrpc": "2.0", "id": 7, "method": method, "params": params }))
}

/// Panggil alat seperti agent. `Err` = alatnya menolak.
fn call(h: &mut H, tool: &str, args: Value) -> Result<Value, String> {
    let ctx = h.ctx.clone();
    let r = h.state_mut().agent_call(&ctx, tool, args);
    h.run_steps(2);
    let text = r.content.iter().find_map(|c| c["text"].as_str()).unwrap_or_default().to_owned();
    if r.failed { Err(text) } else { Ok(serde_json::from_str(&text).unwrap_or(Value::String(text))) }
}

fn texts(h: &H) -> Vec<String> {
    h.state().editor.elems().iter().map(|e| e.text.clone()).collect()
}

#[test]
fn old_and_new_clients_are_both_understood() {
    let hello = ask(json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize",
        "params": { "protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {} } }));
    assert_eq!(hello["result"]["protocolVersion"], "2025-06-18");
    let ahead = ask(json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize",
        "params": { "protocolVersion": "2030-01-01" } }));
    assert_eq!(ahead["result"]["protocolVersion"], "2025-11-25");
    let note = json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }).to_string();
    assert!(protocol::answer(&note, |_, _| Reply::text("")).is_none());

    let found = modern("server/discover", json!({}));
    assert_eq!(found["id"], 7);
    assert_eq!(found["result"]["supportedVersions"], json!([protocol::MODERN]));
    assert_eq!(found["result"]["resultType"], "complete");
    let list = modern("tools/list", json!({}));
    assert_eq!(list["result"]["tools"].as_array().unwrap().len(), tools::list().len());
    assert!(list["result"]["ttlMs"].is_u64() && list["result"]["cacheScope"] == "public");
    let old = ask(json!({ "jsonrpc": "2.0", "id": "a", "method": "tools/list" }));
    assert!(old["id"] == "a" && old["result"].get("resultType").is_none());

    let r = modern("tools/call", json!({ "name": "undo" }));
    assert_eq!(
        (&r["result"]["content"][0]["text"], &r["result"]["isError"]),
        (&json!("undo {}"), &json!(false))
    );
    assert_eq!(modern("tools/call", json!({ "name": "format_disk" }))["error"]["code"], -32602);
    assert_eq!(modern("resources/list", json!({}))["error"]["code"], -32601);
    let strange = ask(json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/list",
        "params": { "_meta": { "io.modelcontextprotocol/protocolVersion": "2031-01-01" } } }));
    assert_eq!(strange["error"]["code"], -32022);
    assert_eq!(strange["error"]["data"]["requested"], "2031-01-01");
    let broken = protocol::answer("{oops", |_, _| Reply::text("")).unwrap();
    assert!(broken.contains("-32700") && !broken.contains('\n'));
}

#[test]
fn the_door_needs_the_key_and_closes_behind() {
    let dir = tmp("agent-link");
    let host = link::Host::start(&dir, || {}).unwrap();
    let file = dir.join("agent.json");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(std::fs::metadata(&file).unwrap().permissions().mode() & 0o777, 0o600);
    }
    let address: Value = serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
    let port = address["port"].as_u64().unwrap() as u16;

    // Tanpa kunci: diputus tanpa jawaban, dan nggak sampai ke aplikasinya.
    use std::io::{Read, Write};
    for line in ["POST / HTTP/1.1\r\nHost: localhost\r\n\r\n", "salah\n[\"undo\",{}]\n"] {
        let mut s = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
        s.write_all(line.as_bytes()).unwrap();
        let mut answer = vec![];
        let _ = s.read_to_end(&mut answer);
        assert!(answer.is_empty());
    }
    assert!(host.take().is_empty());

    let from = dir.clone();
    let asking = std::thread::spawn(move || link::call(Some(&from), "undo", json!({ "a": 1 })));
    let waiting = loop {
        if let Some(c) = host.take().pop() {
            break c;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    };
    assert_eq!((waiting.tool.as_str(), &waiting.args), ("undo", &json!({ "a": 1 })));
    waiting.answer(Reply::text("baris\nbaru"));
    let r = asking.join().unwrap();
    assert!(!r.failed && r.content[0]["text"] == "baris\nbaru");

    drop(host);
    assert!(!file.exists());
    assert!(link::call(Some(&dir), "undo", json!({})).failed);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn an_agent_reaches_the_window_only_when_allowed() {
    let dir = tmp("agent-window");
    let mut h = harness(Doc::default());
    h.state_mut().agents.dir = Some(dir.clone());
    h.run_steps(3);
    assert!(!h.state().agents_can_enter() && !dir.join("agent.json").exists());
    h.state_mut().prefs.agents = true;
    h.run_steps(3);
    assert!(h.state().agents_can_enter());

    // Orangnya lagi menggeser: perubahan menunggu sampai dia selesai.
    let id = shape(&mut h, ShapeKind::Rect, 0.0, 0.0, 100.0, 60.0);
    let p = at(&h, pos2(50.0, 30.0));
    h.hover_at(p);
    h.step();
    h.drag_at(p);
    h.step();
    h.hover_at(p + vec2(40.0, 40.0));
    h.step();
    let from = dir.clone();
    let args = json!({ "changes": [{ "id": id, "text": "Dari AI" }] });
    let asking = std::thread::spawn(move || link::call(Some(&from), "update", args));
    for _ in 0..20 {
        std::thread::sleep(std::time::Duration::from_millis(5));
        h.step();
    }
    assert!(!asking.is_finished() && texts(&h) == [""]);
    h.drop_at(p + vec2(40.0, 40.0));
    while !asking.is_finished() {
        std::thread::sleep(std::time::Duration::from_millis(5));
        h.step();
    }
    assert!(!asking.join().unwrap().failed);
    assert_eq!(texts(&h), ["Dari AI"]);

    h.state_mut().prefs.agents = false;
    h.run_steps(2);
    assert!(!h.state().agents_can_enter() && !dir.join("agent.json").exists());
    drop(h);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn drawing_connects_arranges_and_undoes_in_one_step() {
    let dir = tmp("agent-draw");
    let mut h = harness(Doc::default());
    h.state_mut().versions = Some(Versions::new(&dir));
    let mine = shape(&mut h, ShapeKind::Rect, 0.0, 0.0, 200.0, 100.0);
    h.state_mut().editor.selection = vec![mine];
    let r = call(&mut h, "draw", json!({
        "shapes": [
            { "key": "web", "shape": "Laptop", "text": "Web" },
            { "key": "api", "shape": "Rounded", "text": "Order API with a very long name that needs room", "fill": "#dbeafe", "logo": "rust" },
            { "key": "db", "shape": "database", "text": "PostgreSQL", "logo": "PostgreSQL",
              "simulation": { "role": "Database", "copies": 2 } },
        ],
        "connections": [
            { "from": "web", "to": "api", "label": "HTTPS" },
            { "from": "api", "to": "db", "line": "Dashed" },
            { "from": mine, "to": "web" },
        ],
        "direction": "right",
    }))
    .unwrap();
    shot(&mut h, "agent-draw.png");
    let ed = &h.state().editor;
    assert_eq!((ed.elems().len(), &ed.selection), (7, &vec![mine]));
    let ids: Vec<Id> = r["shapes"].as_array().unwrap().iter().map(|s| s["id"].as_u64().unwrap()).collect();
    let rects: Vec<Rect> = ids.iter().map(|i| ed.get(*i).unwrap().shape().unwrap().1).collect();
    assert!(rects[0].max.x < rects[1].min.x && rects[1].max.x < rects[2].min.x, "{rects:?}");
    assert!(rects.iter().all(|r| r.min.x > 200.0), "nggak menimpa yang sudah ada");
    assert!(rects[1].size().x * rects[1].size().y > 160.0 * 80.0, "membesar supaya muat");
    let db = ed.get(ids[2]).unwrap();
    assert_eq!((db.brand.as_deref(), db.sim.unwrap().copies), (Some("postgresql"), 2));

    let seen = call(&mut h, "read_canvas", json!({})).unwrap();
    assert_eq!(seen["shapes"].as_array().unwrap().len(), 4);
    assert_eq!(seen["connections"][0]["label"], "HTTPS");
    assert_eq!(seen["selected"], json!([mine]));

    call(
        &mut h,
        "update",
        json!({ "changes": [
        { "id": ids[0], "text": "Browser", "shape": "Browser window" },
        { "id": r["connections"][0], "relation": "one to many", "from_label": "1" },
    ] }),
    )
    .unwrap();
    assert_eq!(con(&h, r["connections"][0].as_u64().unwrap()).b.head, Head::ZeroMany);
    let key = h.state().session.draft.clone().unwrap();
    let kept = || Versions::new(&dir).list(&key);
    assert_eq!(kept().iter().filter(|v| v.why == Why::Agent).count(), 1, "satu versi per rangkaian");
    assert_eq!(kept()[0].read().unwrap().pages[0].elements.len(), 1);

    // Agent cuma bisa membatalkan langkahnya sendiri.
    call(&mut h, "undo", json!({})).unwrap();
    call(&mut h, "undo", json!({})).unwrap();
    assert_eq!(h.state().editor.elems().len(), 1);
    assert!(call(&mut h, "undo", json!({})).is_err());
    call(&mut h, "draw", json!({ "shapes": [{ "shape": "Star" }] })).unwrap();
    shape(&mut h, ShapeKind::Rect, 0.0, 300.0, 100.0, 60.0);
    assert!(call(&mut h, "undo", json!({})).is_err(), "orangnya sudah mengubah sesuatu");
    // Orangnya juga tinggal batal seperti biasa.
    h.state_mut().queue.extend([Command::Undo, Command::Undo]);
    h.run_steps(3);
    assert_eq!(h.state().editor.elems().len(), 1);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_refused_change_leaves_everything_alone() {
    let mut h = harness(demo());
    let locked = h.state().editor.elems()[0].id;
    h.state_mut().editor.selection = vec![locked];
    h.state_mut().editor.set_locked(true);
    h.run_steps(2);
    let before = (h.state().editor.doc.clone(), h.state().editor.revision());
    let other = h.state().editor.elems()[1].id;
    for (tool, args, why) in [
        ("draw", json!({ "shapes": [{ "shape": "Rect" }, { "shape": "Blob" }] }), "shapes[1]"),
        ("draw", json!({ "shapes": [{ "shape": "Rect", "colour": "#fff" }] }), "colour"),
        ("draw", json!({ "shapes": [{ "shape": "Rect", "fill": "#ékk" }] }), "not a color"),
        (
            "draw",
            json!({ "shapes": [{ "shape": "Rect" }], "connections": [{ "from": "a", "to": 1 }] }),
            "key",
        ),
        ("draw", json!({}), "at least one"),
        (
            "update",
            json!({ "changes": [{ "id": other, "text": "x" }, { "id": locked, "text": "y" }] }),
            "locked",
        ),
        ("update", json!({ "changes": [{ "id": other, "label": "x" }] }), "does not work"),
        ("update", json!({ "changes": [{ "id": 99_999, "text": "x" }] }), "no element"),
        ("delete", json!({ "ids": [other, locked] }), "locked"),
        ("tidy", json!({ "direction": "down" }), "locked"),
        ("tidy", json!({ "direction": "up" }), "direction"),
        ("insert_diagram", json!({ "text": "halo dunia" }), "not Mermaid"),
        ("insert_diagram", json!({ "text": "flowchart TD\nA-->B", "page": 9 }), "no page 9"),
        ("see_canvas", json!({ "page": 0 }), "no page 0"),
    ] {
        let e = call(&mut h, tool, args.clone()).expect_err(&format!("{tool} {args}"));
        assert!(e.contains(why), "{tool} {args}: {e}");
        assert_eq!((&h.state().editor.doc, h.state().editor.revision()), (&before.0, before.1), "{tool}");
    }
    assert_eq!(h.state().editor.selection, [locked]);
}

#[test]
fn text_pages_pictures_and_simulation_work_for_agents() {
    let mut h = harness(Doc::default());
    let r = call(&mut h, "add_page", json!({ "name": "Sistem" })).unwrap();
    assert_eq!((&r["page"], h.state().editor.page), (&json!(2), 1));
    let r = call(&mut h, "insert_diagram", json!({ "page": 1,
        "text": "```mermaid\nflowchart LR\nU[Users] --> A[API server] --> R[Redis]\nA --> P[(PostgreSQL)]\n```" }))
    .unwrap();
    assert_eq!((r["added"].as_array().unwrap().len(), &r["connections"]), (4, &json!(3)));
    assert_eq!(h.state().editor.page, 0, "orangnya dibawa ke halaman yang diubah");
    let logos: Vec<_> = h.state().editor.elems().iter().filter_map(|e| e.brand.clone()).collect();
    assert_eq!(logos, ["redis", "postgresql"]);
    shot(&mut h, "agent-mermaid.png");

    let ctx = h.ctx.clone();
    let picture = h.state_mut().agent_call(&ctx, "see_canvas", json!({}));
    assert_eq!((picture.failed, &picture.content[0]["mimeType"]), (false, &json!("image/png")));
    use base64::{Engine as _, prelude::BASE64_STANDARD};
    let png = BASE64_STANDARD.decode(picture.content[0]["data"].as_str().unwrap()).unwrap();
    let size = image::load_from_memory(&png).unwrap();
    assert!(size.width().max(size.height()) <= 1601, "{}x{}", size.width(), size.height());
    assert_eq!(call(&mut h, "see_canvas", json!({ "page": 2 })).unwrap(), "This page is empty.");

    let calm = call(&mut h, "simulate", json!({ "requests_per_second": 20 })).unwrap();
    assert!(calm["answered_per_second"].as_f64().unwrap() > 15.0, "{calm}");
    let heavy = call(&mut h, "simulate", json!({ "requests_per_second": 9000 })).unwrap();
    assert!(heavy["failed_per_second"].as_f64().unwrap() > 100.0, "{heavy}");
    assert!(heavy["gives_out_first"]["name"].is_string());
    assert!(call(&mut h, "simulate", json!({ "page": 2 })).is_err());

    for name in ["apachekafka", "Apache Kafka", "apache-kafka"] {
        let args = json!({ "page": 2, "shapes": [{ "shape": "Queue", "logo": name }] });
        call(&mut h, "draw", args).unwrap();
        assert_eq!(h.state().editor.elems().last().unwrap().brand.as_deref(), Some("apache-kafka"));
    }
    let found = call(&mut h, "list_shapes", json!({ "search": "postgres" })).unwrap();
    assert_eq!(found, json!({ "shapes": {}, "logos": ["postgresql"] }));
    let all = call(&mut h, "list_shapes", json!({})).unwrap();
    assert!(all["logos"].as_array().unwrap().len() > 200);
}

/// Tiap isian yang dijanjikan ke agent memang dikenal.
#[test]
fn every_documented_field_is_accepted() {
    let mut h = harness(Doc::default());
    let a = shape(&mut h, ShapeKind::Rect, 0.0, 0.0, 100.0, 60.0);
    let sample = |schema: &Value| -> Value {
        if let Some(v) = schema["enum"].get(0) {
            return v.clone();
        }
        match schema["type"].as_str() {
            Some("integer") => json!(1),
            Some("number") => json!(12.5),
            Some("boolean") => json!(true),
            Some("string") => json!("none"),
            Some("array") => json!([]),
            Some("object") => json!({}),
            _ => json!(a),
        }
    };
    for t in tools::list() {
        let name = t["name"].as_str().unwrap();
        let props = t["inputSchema"]["properties"].as_object().unwrap();
        let mut full = serde_json::Map::new();
        for (key, schema) in props {
            let inner = schema["items"]["properties"].as_object();
            let value = match inner {
                Some(p) => {
                    json!([p.iter().map(|(k, s)| (k.clone(), sample(s))).collect::<serde_json::Map<_, _>>()])
                }
                None => sample(schema),
            };
            full.insert(key.clone(), value);
        }
        if let Err(e) = call(&mut h, name, Value::Object(full)) {
            assert!(!e.contains("The arguments don't fit") && !e.contains("Unknown tool"), "{name}: {e}");
        }
    }
    let sim = &tools::list().iter().find(|t| t["name"] == "draw").unwrap()["inputSchema"]["properties"]["shapes"]
        ["items"]["properties"]["simulation"]["properties"]
        .clone();
    let known = json!(sim::Role::Service.defaults());
    for key in sim.as_object().unwrap().keys() {
        assert!(known.get(key).is_some(), "{key}");
    }
}

#[test]
fn settings_explain_how_to_connect() {
    let dir = tmp("agent-settings");
    let mut h = harness(Doc::default());
    h.state_mut().agents.dir = Some(dir.clone());
    h.state_mut().dialog = Some(Dialog::Settings(Tab::Agents));
    h.run_steps(4);
    assert!(h.query_by_label("Copy the command").is_none());
    h.get_by_label("Let AI agents work in Coretan").click();
    h.run_steps(5);
    assert!(h.state().prefs.agents && h.state().agents_can_enter());
    shot(&mut h, "settings-agents.png");
    h.get_by_label("Copy the command").click();
    h.step();
    let copied = h.output().platform_output.commands.iter().any(
        |c| matches!(c, egui::OutputCommand::CopyText(t) if t.starts_with("claude mcp add") && t.ends_with("\" mcp") && !t.contains(" -- ")),
    );
    assert!(copied);
    #[cfg(unix)]
    {
        // Jalan pintasnya selalu menunjuk ke aplikasi yang terakhir dibuka.
        let link = dir.join("coretan-mcp");
        let here = std::env::current_exe().unwrap();
        assert_eq!(std::fs::read_link(&link).unwrap(), here);
        std::fs::remove_file(&link).unwrap();
        std::os::unix::fs::symlink("/tempat/lama/coretan", &link).unwrap();
        assert_eq!(link::program(Some(&dir)), link);
        assert_eq!(std::fs::read_link(&link).unwrap(), here);
    }
    drop(h);
    std::fs::remove_dir_all(dir).unwrap();
}
