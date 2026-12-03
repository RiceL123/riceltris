use std::io::{BufRead, Write};
use std::time::{Duration, Instant};

use riceltris_net::native::{self, Conn, Host, HostOptions, State};

fn usage() -> ! {
    eprintln!("usage: peer host [JOINERS [PORT]] | peer join OFFER_CODE");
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
    let conns = match args.first().map(String::as_str) {
        Some("host") => {
            let joiners: usize = args.get(1).map_or(Ok(1), |n| n.parse()).unwrap_or_else(|_| usage());
            let port: u16 = args.get(2).map_or(Ok(0), |n| n.parse()).unwrap_or_else(|_| usage());
            let mut host = Host::with_options(HostOptions { port, public_ip: None }).unwrap_or_else(|e| panic!("{e}"));
            line(&format!("PORT {}", host.port()));
            let mut conns = Vec::new();
            for k in 0..joiners {
                let invite = host.invite().unwrap_or_else(|e| panic!("{e}"));
                line(&format!("OFFER {k} {}", invite.code));
                conns.push(host.accept(invite.id, &read_code()).unwrap_or_else(|e| panic!("{e}")));
            }
            conns
        }
        Some("join") => {
            let offer = args.get(1).cloned().unwrap_or_else(|| usage());
            let (conn, answer) = native::join(&offer).unwrap_or_else(|e| panic!("{e}"));
            line(&format!("ANSWER {answer}"));
            vec![conn]
        }
        _ => usage(),
    };
    run(&conns);
}

fn run(conns: &[Conn]) {
    let started = Instant::now();
    let mut greeted = vec![false; conns.len()];
    let mut closed = vec![false; conns.len()];
    let mut echoed = 0;
    while closed.iter().any(|c| !c) {
        for (k, conn) in conns.iter().enumerate() {
            match conn.state() {
                State::Connected if !greeted[k] => {
                    greeted[k] = true;
                    line(&format!("CONNECTED {k} after {:.2}s", started.elapsed().as_secs_f64()));
                    conn.send(format!("hello from native to {k}").as_bytes());
                }
                State::Closed(reason) if !closed[k] => {
                    closed[k] = true;
                    line(&format!("CLOSED {k} {reason}"));
                }
                _ => {}
            }
            while let Some(bytes) = conn.try_recv() {
                let text = String::from_utf8_lossy(&bytes).to_string();
                line(&format!("RECV {k} {text}"));
                if !text.starts_with("echo:") && echoed < 1000 {
                    echoed += 1;
                    conn.send(format!("echo:{text}").as_bytes());
                }
            }
        }
        std::thread::sleep(Duration::from_millis(5));
    }
}
