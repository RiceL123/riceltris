//! Cold Clear 2 for a browser Web Worker. Built with Emscripten (see
//! `scripts/build-web.sh`); `web/cc-worker.js` loads it and relays TBP JSON
//! between the game and these exports:
//!
//! - `cc_send(json)`: one TBP frontend message (or the `riceltris_config`
//!   extension carrying a `BotConfig`).
//! - `cc_work(ms)`: search for up to `ms` milliseconds; returns 0 when idle.
//! - `cc_poll()`: next outgoing TBP message as a C string, or null.

use std::cell::RefCell;
use std::collections::VecDeque;
use std::ffi::{CStr, CString, c_char};
use std::time::Duration;

use cold_clear_2::tbp::FrontendMessage;
use cold_clear_2::{BotConfig, InlineBot};

struct Worker {
    bot: InlineBot,
    outbox: VecDeque<CString>,
    /// Keeps the string returned by the last `cc_poll` alive until the next call.
    current: Option<CString>,
}

thread_local! {
    static WORKER: RefCell<Worker> = RefCell::new(Worker {
        bot: InlineBot::new(BotConfig::default()),
        outbox: VecDeque::new(),
        current: None,
    });
}

fn handle(w: &mut Worker, json: &str) {
    let Ok(value) = serde_json::from_str::<serde_json::Value>(json) else { return };
    if value.get("type").and_then(|t| t.as_str()) == Some("riceltris_config") {
        if let Ok(config) = serde_json::from_value::<BotConfig>(value["config"].clone()) {
            w.bot.set_config(config);
        }
        return;
    }
    let Ok(msg) = serde_json::from_value::<FrontendMessage>(value) else { return };
    for reply in w.bot.handle(msg) {
        if let Ok(s) = serde_json::to_string(&reply) {
            w.outbox.push_back(CString::new(s).expect("JSON has no NULs"));
        }
    }
}

/// # Safety
/// `json` must be a valid NUL-terminated UTF-8 string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn cc_send(json: *const c_char) {
    let json = unsafe { CStr::from_ptr(json) }.to_string_lossy();
    WORKER.with_borrow_mut(|w| handle(w, &json));
}

#[unsafe(no_mangle)]
pub extern "C" fn cc_work(ms: f64) -> i32 {
    WORKER.with_borrow_mut(|w| w.bot.work(Duration::from_secs_f64(ms.max(0.0) / 1000.0)) as i32)
}

#[unsafe(no_mangle)]
pub extern "C" fn cc_poll() -> *const c_char {
    WORKER.with_borrow_mut(|w| {
        w.current = w.outbox.pop_front();
        w.current.as_ref().map_or(std::ptr::null(), |s| s.as_ptr())
    })
}

fn main() {}

// `parking_lot` 0.11 (via the old `instant` crate) links against the legacy
// symbol `_emscripten_get_now`; current Emscripten only provides
// `emscripten_get_now`. Forward one to the other.
#[cfg(target_os = "emscripten")]
mod emscripten_shim {
    unsafe extern "C" {
        fn emscripten_get_now() -> f64;
    }

    #[unsafe(no_mangle)]
    pub extern "C" fn _emscripten_get_now() -> f64 {
        unsafe { emscripten_get_now() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rules_gets_ready() {
        WORKER.with_borrow_mut(|w| handle(w, r#"{"type":"rules"}"#));
        let p = cc_poll();
        assert!(!p.is_null());
        assert_eq!(unsafe { CStr::from_ptr(p) }.to_str().unwrap(), r#"{"type":"ready"}"#);
        assert!(cc_poll().is_null());
    }
}
