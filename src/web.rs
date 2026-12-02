use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use tungstenite::Message;

#[derive(Default)]
struct Latest {
    version: u64,
    text: Arc<String>,
    origin: Option<usize>,
}

pub struct Server {
    stop: Arc<AtomicBool>,
    latest: Arc<Mutex<Latest>>,
    incoming: Receiver<(usize, String)>,
    clients: Arc<AtomicUsize>,
    pub address: String,
}

impl Drop for Server {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

pub fn site_folder() -> Option<PathBuf> {
    let beside = std::env::current_exe().ok().and_then(|exe| exe.parent().map(|dir| dir.join("web")));
    let built = Path::new(env!("CARGO_MANIFEST_DIR")).join("dist");
    [beside, Some(built)].into_iter().flatten().find(|dir| dir.join("index.html").is_file())
}

impl Server {
    pub fn start(ip: &str, port: u16, wake: impl Fn() + Send + Sync + Clone + 'static) -> Result<Self, String> {
        let address = format!("{ip}:{port}");
        let listener = TcpListener::bind(&address).map_err(|e| format!("Cannot open {address}: {e}"))?;
        listener.set_nonblocking(true).map_err(|e| e.to_string())?;
        let stop = Arc::new(AtomicBool::new(false));
        let latest = Arc::new(Mutex::new(Latest::default()));
        let clients = Arc::new(AtomicUsize::new(0));
        let (sender, incoming) = channel();
        let (thread_stop, thread_latest, thread_clients) = (stop.clone(), latest.clone(), clients.clone());
        std::thread::spawn(move || {
            let mut next = 0;
            while !thread_stop.load(Ordering::Relaxed) {
                match listener.accept() {
                    Ok((stream, _)) => {
                        next += 1;
                        let (stop, latest, clients, sender, wake) = (thread_stop.clone(), thread_latest.clone(), thread_clients.clone(), sender.clone(), wake.clone());
                        std::thread::spawn(move || serve(stream, next, stop, latest, clients, sender, wake));
                    }
                    Err(_) => std::thread::sleep(Duration::from_millis(50)),
                }
            }
        });
        Ok(Self { stop, latest, incoming, clients, address })
    }

    pub fn publish(&self, text: String, origin: Option<usize>) {
        let mut latest = self.latest.lock().unwrap();
        latest.version += 1;
        latest.text = Arc::new(text);
        latest.origin = origin;
    }

    pub fn receive(&self) -> Option<(usize, String)> {
        self.incoming.try_iter().last()
    }

    pub fn clients(&self) -> usize {
        self.clients.load(Ordering::Relaxed)
    }
}

fn serve(stream: TcpStream, id: usize, stop: Arc<AtomicBool>, latest: Arc<Mutex<Latest>>, clients: Arc<AtomicUsize>, sender: Sender<(usize, String)>, wake: impl Fn()) {
    stream.set_nonblocking(false).ok();
    stream.set_read_timeout(Some(Duration::from_secs(5))).ok();
    let mut head = [0u8; 2048];
    let Ok(size) = stream.peek(&mut head) else { return };
    let request = String::from_utf8_lossy(&head[..size]).to_ascii_lowercase();
    if !request.contains("upgrade: websocket") {
        serve_file(stream, &request);
        return;
    }
    let Ok(mut socket) = tungstenite::accept(stream) else { return };
    socket.get_ref().set_read_timeout(Some(Duration::from_millis(30))).ok();
    socket.get_ref().set_nodelay(true).ok();
    clients.fetch_add(1, Ordering::Relaxed);
    wake();
    let mut sent = 0;
    while !stop.load(Ordering::Relaxed) {
        let pending = {
            let latest = latest.lock().unwrap();
            (latest.version > sent).then(|| (latest.version, latest.text.clone(), latest.origin))
        };
        if let Some((version, text, origin)) = pending {
            sent = version;
            if origin != Some(id) && socket.send(Message::text(text.as_str())).is_err() {
                break;
            }
        }
        match socket.read() {
            Ok(Message::Text(text)) => {
                sender.send((id, text.to_string())).ok();
                wake();
            }
            Ok(Message::Close(_)) => break,
            Ok(_) => {}
            Err(tungstenite::Error::Io(e)) if matches!(e.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut) => {}
            Err(_) => break,
        }
    }
    clients.fetch_sub(1, Ordering::Relaxed);
    wake();
}

fn content_type(path: &Path) -> &'static str {
    match path.extension().and_then(|e| e.to_str()).unwrap_or_default() {
        "html" => "text/html; charset=utf-8",
        "js" => "text/javascript",
        "wasm" => "application/wasm",
        "css" => "text/css",
        "png" => "image/png",
        "ico" => "image/x-icon",
        "json" => "application/json",
        _ => "application/octet-stream",
    }
}

fn serve_file(mut stream: TcpStream, request: &str) {
    let mut buffer = [0u8; 2048];
    let _ = stream.read(&mut buffer);
    let target = request.split_whitespace().nth(1).unwrap_or("/");
    let target = target.split(['?', '#']).next().unwrap_or("/").trim_start_matches('/');
    let target = if target.is_empty() { "index.html" } else { target };
    let file = site_folder().filter(|_| !target.split('/').any(|part| part == ".." || part.contains(['\\', ':']))).map(|dir| dir.join(target));
    let response = match file.as_ref().and_then(|path| std::fs::read(path).ok().map(|bytes| (path, bytes))) {
        Some((path, bytes)) => {
            let mut head = format!("HTTP/1.1 200 OK\r\nContent-Type: {}\r\nContent-Length: {}\r\nCache-Control: no-cache\r\nConnection: close\r\n\r\n", content_type(path), bytes.len()).into_bytes();
            head.extend(bytes);
            head
        }
        None => {
            let body = if site_folder().is_none() { "The web version is not built. Run trunk build." } else { "Not found" };
            format!("HTTP/1.1 404 Not Found\r\nContent-Type: text/plain\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).into_bytes()
        }
    };
    let _ = stream.write_all(&response);
    let _ = stream.flush();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn serves_page_and_relays_messages() {
        let server = Server::start("127.0.0.1", 18093, || {}).unwrap();
        if site_folder().is_some() {
            let mut http = TcpStream::connect("127.0.0.1:18093").unwrap();
            http.write_all(b"GET / HTTP/1.1\r\nHost: x\r\n\r\n").unwrap();
            let mut reply = String::new();
            http.read_to_string(&mut reply).unwrap();
            assert!(reply.starts_with("HTTP/1.1 200"), "{reply}");
            assert!(reply.contains("<canvas"));
        }
        let mut missing = TcpStream::connect("127.0.0.1:18093").unwrap();
        missing.write_all(b"GET /../Cargo.toml HTTP/1.1\r\n\r\n").unwrap();
        let mut reply = String::new();
        missing.read_to_string(&mut reply).unwrap();
        assert!(reply.starts_with("HTTP/1.1 404"));

        server.publish("hello".into(), None);
        let (mut socket, _) = tungstenite::connect("ws://127.0.0.1:18093/ws").unwrap();
        assert_eq!(socket.read().unwrap().into_text().unwrap().as_str(), "hello");
        socket.send(Message::text("from phone")).unwrap();
        let mut received = None;
        for _ in 0..100 {
            received = server.receive();
            if received.is_some() {
                break;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        assert_eq!(received.map(|r| r.1).as_deref(), Some("from phone"));
        assert_eq!(server.clients(), 1);
    }
}
