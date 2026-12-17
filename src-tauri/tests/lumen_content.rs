//! Drives the secondary Lumen engine through its real, separate content process.
use spark_browser_lib::lumen::{LumenAction, LumenService};
use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::PathBuf;

const PAGE: &str = r##"<!doctype html><title>start</title>
<body style="margin:0"><input id="q" style="display:block;width:200px;height:40px">
<a href="/next" style="display:block;width:200px;height:40px">next</a>
<script>setTimeout(function(){document.title="timer ran"},300)</script>"##;

struct Reply {
    info: serde_json::Value,
    pixels: Vec<u8>,
}

fn parse(reply: Vec<u8>) -> Reply {
    let length = u32::from_le_bytes(reply[..4].try_into().unwrap()) as usize;
    Reply {
        info: serde_json::from_slice(&reply[4..4 + length]).unwrap(),
        pixels: reply[4 + length..].to_vec(),
    }
}

fn serve() -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("http://{}/", listener.local_addr().unwrap());
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let mut stream = stream.unwrap();
            let mut request = [0; 4096];
            let read = stream.read(&mut request).unwrap_or(0);
            let body = if request[..read].starts_with(b"GET /next") {
                "<!doctype html><title>next page</title><p>next"
            } else {
                PAGE
            };
            let _ = write!(stream, "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
        }
    });
    address
}

#[test]
fn a_page_runs_in_the_content_process_with_keyboard_timers_and_history() {
    let service =
        LumenService::with_helper(PathBuf::from(env!("CARGO_BIN_EXE_spark-lumen-content")));
    let url = serve();
    let act =
        |action| tauri::async_runtime::block_on(service.interact("tab".into(), action)).map(parse);
    let open = || {
        tauri::async_runtime::block_on(service.open("tab".into(), url.clone(), 640, 480)).map(parse)
    };

    let first = open().unwrap();
    assert_eq!(first.info["title"], "start");
    assert_eq!(first.pixels.len(), 640 * 480 * 4);

    // Page time only moves when Spark says so.
    for _ in 0..5 {
        act(LumenAction::Tick { elapsed_ms: 100 }).unwrap();
    }
    let idle = act(LumenAction::Tick { elapsed_ms: 100 }).unwrap();
    assert_eq!(idle.info["title"], "timer ran");
    assert!(idle.pixels.is_empty(), "an unchanged page sends no pixels");

    let focused = act(LumenAction::Click { x: 20.0, y: 20.0 }).unwrap();
    let typed = act(LumenAction::Text {
        text: "olá".into()
    })
    .unwrap();
    assert!(!typed.pixels.is_empty());
    assert_ne!(typed.pixels, focused.pixels, "typed text must be visible");
    let erased = act(LumenAction::Key {
        key: "Backspace".into(),
        shift: false,
        control: false,
    })
    .unwrap();
    assert_ne!(erased.pixels, typed.pixels);

    let next = act(LumenAction::Click { x: 20.0, y: 60.0 }).unwrap();
    assert_eq!(next.info["title"], "next page");
    assert_eq!(next.info["canGoBack"], true);
    assert_eq!(act(LumenAction::Back).unwrap().info["title"], "start");

    service.close("tab");
    assert!(act(LumenAction::Reload).is_err());
    assert_eq!(open().unwrap().info["title"], "start");
    service.close("tab");
}

#[test]
fn a_missing_content_process_is_an_error_and_not_a_crash() {
    let service = LumenService::with_helper(std::env::temp_dir().join("no-such-lumen-helper"));
    let result = tauri::async_runtime::block_on(service.open(
        "tab".into(),
        "http://127.0.0.1:9/".into(),
        640,
        480,
    ));
    assert!(result.unwrap_err().starts_with("lumen.start_failed"));
}
