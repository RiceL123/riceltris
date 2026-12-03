use std::io::Read;

use riceltris_net::code;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = match (args.first().map(String::as_str), args.get(1)) {
        (Some("to-code"), None) => {
            let mut sdp = String::new();
            std::io::stdin().read_to_string(&mut sdp).unwrap_or_default();
            code::sdp_code(&sdp)
        }
        (Some("add-address"), Some(ip)) => match (ip.parse(), args.get(2)) {
            (Ok(ip), Some(c)) => code::add_address(c, ip),
            _ => Err(code::CodeError::Encoding),
        },
        (Some("drop-names"), Some(c)) => code::Description::from_code(c).map(|mut d| {
            d.candidates.retain(|c| matches!(c.address, code::Address::Ip(_)));
            d.to_code()
        }),
        (Some("offer-sdp"), Some(c)) => code::offer_sdp(c),
        (Some("answer-sdp"), Some(c)) => code::answer_sdp(c),
        _ => {
            eprintln!("usage: codec to-code < SDP | codec offer-sdp CODE | codec answer-sdp CODE");
            std::process::exit(2);
        }
    };
    match result {
        Ok(out) => print!("{out}"),
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(1);
        }
    }
}
