use std::io::{BufRead, Write};
use std::time::{Duration, Instant};

use riceltris_net::native::{self, Conn, Host, State};

fn usage() -> ! {
    eprintln!("usage: peer host | peer join OFFER_CODE");
    std::process::exit(2);
}

fn line(text: &str) {
    let mut out = std::io::stdout().lock();
    let _ = writeln!(out, "{text}");
    let _ = out.flush();
}

fn read_code() -> String {
    let mut s = String::new();
    std::io::stdin().lock().read_line(&mut s).unwrap_or_default();
    s.trim().to_string()
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let conn = match args.first().map(String::as_str) {
        Some("host") => {
            let mut host = Host::new().unwrap_or_else(|e| panic!("{e}"));
            line(&format!("OFFER {}", host.offer_code()));
            host.accept(&read_code()).unwrap_or_else(|e| panic!("{e}"))
        }
        Some("join") => {
            let offer = args.get(1).cloned().unwrap_or_else(|| usage());
            let (conn, answer) = native::join(&offer).unwrap_or_else(|e| panic!("{e}"));
            line(&format!("ANSWER {answer}"));
            conn
        }
        _ => usage(),
    };
    run(&conn);
}

fn run(conn: &Conn) {
    let started = Instant::now();
    let mut greeted = false;
    let mut echoed = 0;
    loop {
        match conn.state() {
            State::Connected if !greeted => {
                greeted = true;
                line(&format!("CONNECTED after {:.2}s", started.elapsed().as_secs_f64()));
                conn.send(b"hello from native");
            }
            State::Closed(reason) => {
                line(&format!("CLOSED {reason}"));
                return;
            }
            _ => {}
        }
        while let Some(bytes) = conn.try_recv() {
            let text = String::from_utf8_lossy(&bytes).to_string();
            line(&format!("RECV {text}"));
            if !text.starts_with("echo:") && echoed < 1000 {
                echoed += 1;
                conn.send(format!("echo:{text}").as_bytes());
            }
        }
        std::thread::sleep(Duration::from_millis(5));
    }
}
