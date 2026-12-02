//! The copilot's conversations: one file in the app's own folder, and a panel that comes back with
//! what the reader left — the turns, the reasoning that was folded, the title of each chat.
//!
//! Everything here is the real app: the real store, the real config, the real frame loop. The only
//! stand-in is the endpoint, a socket that answers one request.

use metamind_app::{render, App, Frame};
use metamind_ui::{Fonts, Pixmap};
use serde_json::Value;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::time::Duration;

/// A server that answers one request with `reply` and hands back the body it received.
fn answer_once(reply: &'static str) -> (String, std::thread::JoinHandle<Value>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let handle = std::thread::spawn(move || {
        let Ok((mut sock, _)) = listener.accept() else { return Value::Null };
        sock.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
        let mut reader = BufReader::new(sock.try_clone().unwrap());
        let mut head = String::new();
        loop {
            let mut line = String::new();
            if reader.read_line(&mut line).unwrap_or(0) == 0 || line == "\r\n" {
                break;
            }
            head.push_str(&line);
        }
        let len: usize = head
            .lines()
            .find_map(|l| l.to_ascii_lowercase().strip_prefix("content-length:").map(str::to_string))
            .and_then(|v| v.trim().parse().ok())
            .unwrap_or(0);
        let mut body = vec![0u8; len];
        let _ = reader.read_exact(&mut body);
        let out = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{reply}",
            reply.len()
        );
        let _ = sock.write_all(out.as_bytes());
        serde_json::from_slice(&body).unwrap_or(Value::Null)
    });
    (format!("http://{addr}"), handle)
}

/// An app on `dir` with the copilot pointed at `base`.
fn app_with_ai(dir: &tempfile::TempDir, base: &str) -> App {
    std::fs::create_dir_all(dir.path().join(".obsidian")).unwrap();
    let config = format!(r#"{{"ai.base_url":"{base}","ai.model":"test","ai.api_key":"sk-test"}}"#);
    std::fs::write(dir.path().join(".obsidian/app.json"), config).unwrap();
    let mut app = App::open(dir.path()).unwrap();
    app.run("ai:open");
    app
}

fn frame(app: &mut App, fonts: &mut Fonts) -> Frame {
    let mut pm = Pixmap::new(1100, 760).unwrap();
    render(app, fonts, &mut pm, 1.0)
}

/// Answers a turn: what came back with its reasoning, and the price the provider reported.
const TURN: &str = "data: {\"choices\":[{\"delta\":{\"reasoning_content\":\"El lector pregunta por \"}}]}\n\n\
data: {\"choices\":[{\"delta\":{\"reasoning_content\":\"la derivada.\"}}]}\n\n\
data: {\"choices\":[{\"delta\":{\"content\":\"La derivada mide \"}}]}\n\n\
data: {\"choices\":[{\"delta\":{\"content\":\"cuánto cambia.\"}}]}\n\n\
data: {\"choices\":[],\"usage\":{\"prompt_tokens\":1200,\"completion_tokens\":40,\"cost\":0.0004}}\n\n\
data: [DONE]\n\n";

/// Runs a whole turn against a fresh app: the question, the stream, the frames until it settles.
fn ask(app: &mut App, fonts: &mut Fonts, question: &str) {
    app.ai.input = question.to_string();
    app.run("ai:send");
    for _ in 0..60 {
        frame(app, fonts);
        if !app.ai.streaming {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(!app.ai.streaming, "the turn settles");
}

#[test]
fn a_conversation_survives_the_app_being_closed() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("Home.md"), "# Home\n\nUna nota.\n").unwrap();
    let (base, server) = answer_once(TURN);
    let mut fonts = Fonts::new();
    let mut app = app_with_ai(&dir, &base);
    ask(&mut app, &mut fonts, "¿Qué mide la derivada?");
    server.join().unwrap();
    // One more frame after the answer: the file is written when the turn is done, before it
    // stops drawing.
    frame(&mut app, &mut fonts);

    let path = dir.path().join(".metamind/ai/chats.json");
    let saved = std::fs::read_to_string(&path).expect("the conversation is on disk");
    assert!(!saved.contains("sk-test"), "la clave no se escribe con las conversaciones");
    let v: Value = serde_json::from_str(&saved).unwrap();
    assert_eq!(v["version"], 1);
    assert_eq!(v["chats"][0]["messages"][0]["content"], "¿Qué mide la derivada?");
    assert_eq!(v["chats"][0]["messages"][1]["content"], "La derivada mide cuánto cambia.");
    assert_eq!(
        v["chats"][0]["messages"][1]["reasoning"], "El lector pregunta por la derivada.",
        "lo que el modelo pensó queda escrito"
    );
    assert_eq!(v["chats"][0]["messages"][1]["cost"], 0.0004);
    assert_eq!(v["chats"][0]["title"], "¿Qué mide la derivada?", "the question names the chat");

    // The next run of the app opens with that conversation and its folded reasoning.
    let reopened = App::open(dir.path()).unwrap();
    assert_eq!(reopened.ai.messages().len(), 2);
    assert_eq!(reopened.ai.messages()[1].content, "La derivada mide cuánto cambia.");
    assert!(reopened.ai.messages()[1].reasoning_ms > 0, "the clock of the reasoning was kept");
    assert!(!reopened.ai.messages()[1].thinking_open, "and its folded state");
}

#[test]
fn a_new_conversation_leaves_the_old_one_in_the_history() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("Home.md"), "# Home\n").unwrap();
    let (base, server) = answer_once(TURN);
    let mut fonts = Fonts::new();
    let mut app = app_with_ai(&dir, &base);
    ask(&mut app, &mut fonts, "¿Qué mide la derivada?");
    server.join().unwrap();
    frame(&mut app, &mut fonts);

    app.run("ai:new");
    assert!(app.ai.messages().is_empty(), "the panel starts clean");
    assert_eq!(app.ai.chats.len(), 2, "and the old conversation is still there");
    frame(&mut app, &mut fonts);

    // The menu lists both, newest first, and a click comes back to the first one.
    let first = app.ai.chats[0].id;
    app.run(&format!("ai:chat:{first}"));
    assert_eq!(app.ai.messages().len(), 2);
    assert_eq!(app.ai.chats[app.ai.active].title, "¿Qué mide la derivada?");

    // Deleting the chat on screen leaves the other one, and the file says so.
    app.run("ai:delete-chat");
    frame(&mut app, &mut fonts);
    let saved: Value =
        serde_json::from_str(&std::fs::read_to_string(dir.path().join(".metamind/ai/chats.json")).unwrap())
            .unwrap();
    assert_eq!(saved["chats"].as_array().unwrap().len(), 1);
}

#[test]
fn a_question_can_be_asked_again_and_the_answer_replaced() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("Home.md"), "# Home\n").unwrap();
    let (base, server) = answer_once(TURN);
    let mut fonts = Fonts::new();
    let mut app = app_with_ai(&dir, &base);
    ask(&mut app, &mut fonts, "¿Qué mide la derivada?");
    server.join().unwrap();
    frame(&mut app, &mut fonts);
    assert_eq!(app.ai.messages().len(), 2);

    // The second endpoint answers the same question with a different answer.
    let (base2, server2) = answer_once(
        "data: {\"choices\":[{\"delta\":{\"content\":\"Mide el cambio.\"}}]}\n\ndata: [DONE]\n\n",
    );
    // The profile is the one on screen: point it at the new endpoint, as Ajustes would.
    let mut cfg = app.ai_config();
    cfg.profiles[0].base_url = base2;
    app.set_ai_config(&cfg);
    app.run("ai:regenerate");
    for _ in 0..60 {
        frame(&mut app, &mut fonts);
        if !app.ai.streaming {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    server2.join().unwrap();
    let answers: Vec<&str> =
        app.ai.messages().iter().filter(|m| m.role == "assistant").map(|m| m.content.as_str()).collect();
    assert_eq!(answers, vec!["Mide el cambio."], "the old answer is gone, not stacked");
    assert_eq!(
        app.ai.messages().iter().filter(|m| m.role == "user").count(),
        1,
        "the question is asked once"
    );
}

#[test]
fn stopping_an_answer_keeps_what_was_written() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("Home.md"), "# Home\n").unwrap();
    // The server writes two chunks and then holds the connection: the reader stops in the middle.
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let handle = std::thread::spawn(move || {
        let Ok((mut sock, _)) = listener.accept() else { return };
        let mut reader = BufReader::new(sock.try_clone().unwrap());
        loop {
            let mut line = String::new();
            if reader.read_line(&mut line).unwrap_or(0) == 0 || line == "\r\n" {
                break;
            }
        }
        let head = "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\n\r\n";
        let _ = sock.write_all(head.as_bytes());
        let _ = sock.write_all(b"data: {\"choices\":[{\"delta\":{\"content\":\"Primera parte.\"}}]}\n\n");
        let _ = sock.flush();
        std::thread::sleep(Duration::from_millis(1500));
    });
    let mut fonts = Fonts::new();
    let mut app = app_with_ai(&dir, &format!("http://{addr}"));
    app.ai.input = "Contame algo largo".into();
    app.run("ai:send");
    for _ in 0..40 {
        frame(&mut app, &mut fonts);
        if app.ai.messages().last().is_some_and(|m| !m.content.is_empty()) {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(app.ai.streaming, "the answer is still coming when the reader stops it");
    app.run("ai:stop");
    assert!(!app.ai.streaming);
    let last = app.ai.messages().last().expect("the partial answer stays");
    assert_eq!(last.content, "Primera parte.");
    drop(app);
    handle.join().unwrap();
}
