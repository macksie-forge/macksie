mod knowledge;
use std::{
    fs,
    sync::{Arc, Mutex},
    thread,
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use tiny_http::{Response, Server};

fn main() {
    fs::create_dir_all(".macksie").ok();

    let state = Arc::new(Mutex::new(String::new()));

    {
        let state = state.clone();

        thread::spawn(move || {
            let server = Server::http("127.0.0.1:8765").unwrap();

            for request in server.incoming_requests() {
                let body = state.lock().unwrap().clone();
                let _ = request.respond(
                    Response::from_string(body).with_header(
                        "Content-Type: application/json"
                            .parse::<tiny_http::Header>()
                            .unwrap(),
                    ),
                );
            }
        });
    }

    loop {
        let mission = fs::read_to_string(".macksie/state.txt")
            .unwrap_or_else(|_| "No mission".into())
            .trim()
            .to_string();

        let json = format!(
            r#"{{"online":true,"mission":"{}","timestamp":{}}}"#,
            mission,
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_secs()
        );

        fs::write(".macksie/status.json", &json).ok();
        *state.lock().unwrap() = json;

        thread::sleep(Duration::from_secs(1));
    }
}
