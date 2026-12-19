//! Test-only transport for running the release WebAssembly UI with the real
//! application service in Playwright. No listening socket or production flags.
use chuma_engine::{Engine, runtime::bundled_dir};
use chuma_model::*;
use std::io::{BufRead, Write};
fn main() {
    let test = tempfile::tempdir().unwrap();
    let service = Engine::open(test.path(), &bundled_dir().unwrap()).unwrap();
    service.desktop(true, Some(false));
    service.start_worker();
    for line in std::io::stdin().lock().lines().map_while(Result::ok) {
        let response = serde_json::from_str::<Request>(&line)
            .map_err(|e| e.to_string())
            .and_then(|req| {
                if matches!(
                    req,
                    Request::Connect { .. } | Request::ReconnectRouting { .. }
                ) && service.settings().mode != Mode::Local
                {
                    return Err("The UI fixture only supports loopback connections.".into());
                }
                service
                    .handle(req)
                    .map_err(|error| error.translated(service.settings().language).to_owned())
            });
        println!("{}", serde_json::to_string(&response).unwrap());
        std::io::stdout().flush().unwrap();
    }
    service.shutdown();
}
