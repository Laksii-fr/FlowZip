//! Only in debug builds: FLOWZIP_TRY=script.js runs that script in FlowZip's window once it is there, to
//! try the real app without a hand on it. `tell(text)` prints, `within(label, js)` runs something in
//! another window, `quit(code)` ends. tests/trial/ has some; tests/trial.py runs them.

use tauri::{AppHandle, Manager as _};

const HELP: &str = "const { invoke } = window.__TAURI__.core;
const tell = (...all) => invoke('trial', { what: 'tell', value: all.map((a) => typeof a === 'string' ? a : JSON.stringify(a)).join(' ') });
const quit = (code = 0) => invoke('trial', { what: 'quit', value: String(code) });
const within = (label, js) => invoke('trial', { what: label, value: `(async () => { const { invoke } = window.__TAURI__.core; const tell = (...all) => invoke('trial', { what: 'tell', value: all.map((a) => typeof a === 'string' ? a : JSON.stringify(a)).join(' ') }); try { ${js} } catch (e) { tell('FAILED in ' + '${label}: ' + e + ' ' + (e?.stack ?? '')); } })()` });
// Not by the page's own clock, and in small steps: a Mac puts a page to sleep that nobody sees and that is still.
const wait = async (ms) => { for (const end = Date.now() + ms; Date.now() < end;) await invoke('trial_wait', { ms: Math.min(200, Math.max(1, end - Date.now())) }); };
const until = async (what, test, ms = 15000) => { const end = Date.now() + ms; for (;;) { const v = await test(); if (v) return v; if (Date.now() > end) throw new Error('not in time: ' + what); await wait(100); } };
const is = (what, yes, more) => { if (!yes) throw new Error(what + ': ' + JSON.stringify(more)); tell('ok  ' + what); };
";

#[tauri::command]
pub async fn trial_wait(ms: u64) {
    tokio::time::sleep(std::time::Duration::from_millis(ms)).await;
}

#[tauri::command]
pub fn trial(app: AppHandle, what: String, value: String) {
    match what.as_str() {
        "tell" => println!("{value}"),
        "quit" => app.exit(value.parse().unwrap_or(1)),
        label => match app.get_webview_window(label) {
            Some(w) => drop(w.eval(value)),
            None => println!("FAILED: there is no window {label}"),
        },
    }
}

pub fn begin(app: &AppHandle) {
    let Some(file) = std::env::var_os("FLOWZIP_TRY") else {
        return;
    };
    let script = std::fs::read_to_string(file).expect("the script");
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(std::time::Duration::from_secs(2)).await;
        let js = format!(
            "(async () => {{ {HELP} try {{ {script}\n }} catch (e) {{ await tell('FAILED ' + e); await quit(1); }} await quit(0); }})()"
        );
        if let Some(main) = app.get_webview_window("main") {
            let _ = main.eval(js);
        }
    });
}
