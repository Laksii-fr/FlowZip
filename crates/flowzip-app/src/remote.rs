//! FlowZip from a phone: a page that shows the downloads, pauses them and takes links. Off unless the
//! user turns it on, and then only for those in the same network who have its address, a part of which
//! nobody can guess. Nothing can be deleted, opened or read through it.

use std::net::{IpAddr, Ipv4Addr, SocketAddr, UdpSocket};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::json;
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
use tokio::net::{TcpListener, TcpStream};

use crate::manager::Manager;

const PAGE: &str = include_str!("../ui/remote.html");
/// A request may be at most this long, and take this long.
const MOST: usize = 32 << 10;
const TIME: Duration = Duration::from_secs(45);
/// Tried first, so that the address stays the same.
const PORT: u16 = 47113;

#[derive(Default)]
pub struct Remote(Mutex<Option<(u16, String, tokio::task::AbortHandle)>>);

/// Whether `ip` is in a network of one's own, not on the internet.
fn is_near(ip: IpAddr) -> bool {
    match ip.to_canonical() {
        IpAddr::V4(a) => a.is_private() || a.is_loopback() || a.is_link_local(),
        IpAddr::V6(a) => a.is_loopback() || a.is_unique_local() || a.is_unicast_link_local(),
    }
}

/// This computer's address in its network. Nothing is sent for it.
fn here() -> IpAddr {
    let asked = UdpSocket::bind("0.0.0.0:0").and_then(|s| {
        s.connect("192.0.2.1:9")?;
        s.local_addr()
    });
    asked.map_or(Ipv4Addr::LOCALHOST.into(), |a| a.ip())
}

impl Remote {
    /// Serve the page or not, as the settings of `manager` have it.
    pub async fn follow(&self, manager: &Arc<Manager>) -> anyhow::Result<()> {
        let key = manager.settings().remote;
        let running = self.lock().as_ref().map(|r| r.1.clone());
        if running == key {
            return Ok(());
        }
        if let Some((.., task)) = self.lock().take() {
            task.abort();
        }
        let Some(key) = key else { return Ok(()) };
        let any = Ipv4Addr::UNSPECIFIED;
        let listener = match TcpListener::bind((any, PORT)).await {
            Ok(l) => l,
            Err(_) => TcpListener::bind((any, 0)).await?,
        };
        let port = listener.local_addr()?.port();
        let task = tokio::spawn(accept(listener, manager.clone(), key.clone()));
        *self.lock() = Some((port, key, task.abort_handle()));
        Ok(())
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Option<(u16, String, tokio::task::AbortHandle)>> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Where it is, and that as a picture for a phone's camera.
    pub fn address(&self) -> Option<(String, String)> {
        let (port, key) = self.lock().as_ref().map(|r| (r.0, r.1.clone()))?;
        let url = format!("http://{}/{key}/", SocketAddr::new(here(), port));
        let code = qrcode::QrCode::new(&url).ok()?;
        let svg = code
            .render::<qrcode::render::svg::Color>()
            .min_dimensions(180, 180)
            .build();
        Some((url, svg))
    }
}

async fn accept(listener: TcpListener, manager: Arc<Manager>, key: String) {
    loop {
        let Ok((stream, from)) = listener.accept().await else {
            tokio::time::sleep(Duration::from_millis(100)).await;
            continue;
        };
        if is_near(from.ip()) {
            let (manager, key) = (manager.clone(), key.clone());
            tokio::spawn(async move {
                let _ = tokio::time::timeout(TIME, serve(stream, &manager, &key)).await;
            });
        }
    }
}

async fn serve(mut stream: TcpStream, manager: &Arc<Manager>, key: &str) -> Option<()> {
    let mut asked = Vec::new();
    let mut buf = [0; 4096];
    let (head, mut body) = loop {
        let n = stream.read(&mut buf).await.ok().filter(|n| *n > 0)?;
        asked.extend_from_slice(&buf[..n]);
        if let Some(end) = asked.windows(4).position(|w| w == b"\r\n\r\n") {
            break (
                String::from_utf8_lossy(&asked[..end]).into_owned(),
                asked[end + 4..].to_vec(),
            );
        }
        if asked.len() > MOST {
            return None;
        }
    };
    let field = |name: &str| {
        let mut lines = head.lines().skip(1).filter_map(|l| l.split_once(':'));
        lines
            .find(|(k, _)| k.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.trim().to_owned())
    };
    let length: usize = field("content-length")
        .and_then(|n| n.parse().ok())
        .unwrap_or(0);
    if length > MOST {
        return None;
    }
    while body.len() < length {
        let n = stream.read(&mut buf).await.ok().filter(|n| *n > 0)?;
        body.extend_from_slice(&buf[..n]);
    }
    let mut words = head.split(' ');
    let (method, path) = (words.next()?, words.next()?);
    let what = path
        .strip_prefix('/')
        .and_then(|p| p.strip_prefix(key))
        .and_then(|p| p.strip_prefix('/'));
    let page = "text/html; charset=utf-8";
    let (status, kind, answer) = match (method, what) {
        ("GET", Some("")) => ("200 OK", page, PAGE.to_owned()),
        ("GET", Some("list")) => (
            "200 OK",
            "application/json",
            manager.brief_of(200).to_string(),
        ),
        // From its own page: another site's can't send this kind of request without asking.
        ("POST", Some("do")) if field("x-flowzip").is_some() => {
            let answer = done(manager, &body).await;
            ("200 OK", "application/json", answer.to_string())
        }
        _ => (
            "404 Not Found",
            "text/plain",
            "There is nothing here.".to_owned(),
        ),
    };
    let head = format!(
        "HTTP/1.1 {status}\r\nContent-Type: {kind}\r\nContent-Length: {}\r\nCache-Control: no-store\r\n\
         Referrer-Policy: no-referrer\r\nX-Content-Type-Options: nosniff\r\nX-Frame-Options: DENY\r\n\
         Content-Security-Policy: default-src 'none'; style-src 'unsafe-inline'; script-src 'unsafe-inline'; connect-src 'self'\r\n\
         Connection: close\r\n\r\n",
        answer.len()
    );
    stream.write_all(head.as_bytes()).await.ok()?;
    stream.write_all(answer.as_bytes()).await.ok()
}

/// Do what the page asks: "pause" or "resume" a download by its number, or "add" a link.
async fn done(manager: &Arc<Manager>, body: &[u8]) -> serde_json::Value {
    let asked: serde_json::Value = serde_json::from_slice(body).unwrap_or_default();
    let id = asked["id"].as_u64();
    match (asked["what"].as_str(), id) {
        (Some("pause"), Some(id)) => manager.pause(id),
        (Some("resume"), Some(id)) => manager.resume(id),
        (Some("add"), _) => {
            let link = asked["link"].as_str().unwrap_or_default().trim().to_owned();
            // Only from the web: nothing of this computer's own.
            let web = ["http://", "https://", "magnet:?"]
                .iter()
                .any(|s| link.to_lowercase().starts_with(s));
            if !web || manager.add_from_feed(&link, None).await.is_err() {
                return json!({ "ok": false, "why": "That link can't be downloaded, or it is in the list already." });
            }
        }
        _ => return json!({ "ok": false }),
    }
    json!({ "ok": true })
}
