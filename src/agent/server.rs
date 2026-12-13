//! The loopback server that accepts requests and queues them for a frontend.
use super::{Body, Request, encode};
use std::{
    io::{BufRead, BufReader, Read, Write},
    net::{Ipv4Addr, TcpListener, TcpStream},
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    time::{Duration, Instant},
};

/// Maximum time a request waits for the window to take it.
const START_TIMEOUT: Duration = Duration::from_secs(30);
const MAX_REQUEST_BYTES: u64 = 1 << 20;
/// How long a new connection has to send the session key.
const KEY_TIMEOUT: Duration = Duration::from_secs(10);
const MAX_LIVE_CONNECTIONS: usize = 16;
const ERROR_DRAIN_LIMIT: usize = 65_536;
const ERROR_DRAIN_TIMEOUT: Duration = Duration::from_millis(50);

/// Returns the reply of one request to the client that sent it.
pub struct Responder(mpsc::Sender<String>);

impl Responder {
    pub fn send(self, reply: Result<Body, String>) {
        // The client can disconnect. Its reply then has no reader.
        let _ = self.0.send(encode(&reply));
    }
}

struct Incoming {
    request: Request,
    /// Set by whichever side acts first: the window when it takes the
    /// request, or the connection when it stops waiting.
    claimed: Arc<AtomicBool>,
    reply: mpsc::Sender<String>,
}

type Waker = Arc<Mutex<Option<Box<dyn Fn() + Send>>>>;

/// Where a session on `port` keeps its key, in the application's data folder.
pub(super) fn key_path(folder: &Path, port: u16) -> PathBuf {
    folder.join(format!("agent-{port}.key"))
}

/// A key that another program cannot guess. The standard library seeds each
/// hasher from the operating system's random source.
fn new_key() -> String {
    use std::hash::{BuildHasher, Hasher};
    (0..4)
        .map(|_| {
            let state = std::collections::hash_map::RandomState::new();
            format!("{:016x}", state.build_hasher().finish())
        })
        .collect()
}

/// Accepts requests on the loopback interface and queues them for a frontend.
pub struct Server {
    port: u16,
    key: String,
    key_file: PathBuf,
    incoming: mpsc::Receiver<Incoming>,
    waker: Waker,
    stopping: Arc<AtomicBool>,
    listener: Option<std::thread::JoinHandle<()>>,
    pub(super) connections: Arc<Mutex<Vec<std::sync::Weak<TcpStream>>>>,
}

impl Drop for Server {
    fn drop(&mut self) {
        // Remove the key before releasing the port, so a replacement session's
        // key cannot be removed by this session's cleanup.
        let _ = std::fs::remove_file(&self.key_file);
        self.stopping.store(true, Ordering::SeqCst);
        // Wake accept so the listener releases the port before Drop returns.
        // Without that connection, accept can block forever and prevent the
        // window from closing.
        if TcpStream::connect((Ipv4Addr::LOCALHOST, self.port)).is_ok()
            && let Some(listener) = self.listener.take()
        {
            let _ = listener.join();
        }
        if let Ok(connections) = self.connections.lock() {
            for connection in connections.iter().filter_map(std::sync::Weak::upgrade) {
                let _ = connection.shutdown(std::net::Shutdown::Both);
            }
        }
        if let Ok(mut wake) = self.waker.lock() {
            *wake = None;
        }
    }
}

impl Server {
    /// Use the same application data folder as the command-line client.
    pub fn start_local(port: u16) -> Result<Self, String> {
        Self::start(port, &crate::project_io::data_root())
    }

    /// Listen on `port` and write the session key to `folder`. A client must
    /// send the key first. The file uses default file system permissions.
    pub fn start(port: u16, folder: &Path) -> Result<Self, String> {
        Self::start_with(port, folder, START_TIMEOUT)
    }

    pub(super) fn start_with(
        port: u16,
        folder: &Path,
        start_timeout: Duration,
    ) -> Result<Self, String> {
        let (listener, port) = bind_listener(port)?;
        let key = new_key();
        let key_file = write_key_file(folder, port, &key)?;
        let (sender, incoming) = mpsc::channel();
        let waker = Waker::default();
        let stopping = Arc::new(AtomicBool::new(false));
        let connections = Arc::new(Mutex::new(Vec::<std::sync::Weak<TcpStream>>::new()));
        let accept = AcceptLoop {
            listener,
            stop: Arc::clone(&stopping),
            clients: Arc::clone(&connections),
            sender,
            wake: waker.clone(),
            expected: key.clone(),
            start_timeout,
        };
        let listener = std::thread::Builder::new()
            .name("mixjam-techno-agent".into())
            .spawn(move || run_accept_loop(accept))
            .map_err(|error| {
                let _ = std::fs::remove_file(&key_file);
                format!("Cannot start the agent listener: {error}")
            })?;
        Ok(Self {
            port,
            key,
            key_file,
            incoming,
            waker,
            stopping,
            listener: Some(listener),
            connections,
        })
    }

    pub fn port(&self) -> u16 {
        self.port
    }

    pub fn key(&self) -> &str {
        &self.key
    }

    /// Call `waker` from the connection thread whenever a request arrives.
    pub fn set_waker(&self, waker: impl Fn() + Send + 'static) {
        if let Ok(mut slot) = self.waker.lock() {
            *slot = Some(Box::new(waker));
        }
    }

    /// The next request that a client still waits for.
    pub fn next(&self) -> Option<(Request, Responder)> {
        loop {
            let incoming = self.incoming.try_recv().ok()?;
            if !incoming.claimed.swap(true, Ordering::SeqCst) {
                return Some((incoming.request, Responder(incoming.reply)));
            }
        }
    }
}

struct AcceptLoop {
    listener: TcpListener,
    stop: Arc<AtomicBool>,
    clients: Arc<Mutex<Vec<std::sync::Weak<TcpStream>>>>,
    sender: mpsc::Sender<Incoming>,
    wake: Waker,
    expected: String,
    start_timeout: Duration,
}

fn bind_listener(port: u16) -> Result<(TcpListener, u16), String> {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, port))
        .map_err(|error| format!("Cannot listen for agents on port {port}: {error}"))?;
    let port = listener
        .local_addr()
        .map_err(|error| error.to_string())?
        .port();
    Ok((listener, port))
}

fn write_key_file(folder: &Path, port: u16, key: &str) -> Result<PathBuf, String> {
    let key_file = key_path(folder, port);
    std::fs::create_dir_all(folder)
        .map_err(|error| error.to_string())
        .and_then(|()| crate::atomic_file::write(&key_file, key.as_bytes()))
        .map_err(|error| format!("Cannot write the agent key: {error}"))?;
    Ok(key_file)
}

fn admit_client(clients: &Mutex<Vec<std::sync::Weak<TcpStream>>>, stream: &Arc<TcpStream>) -> bool {
    let Ok(mut clients) = clients.lock() else {
        return false;
    };
    clients.retain(|client| client.strong_count() > 0);
    if clients.len() >= MAX_LIVE_CONNECTIONS {
        return false;
    }
    clients.push(Arc::downgrade(stream));
    true
}

fn run_accept_loop(state: AcceptLoop) {
    while !state.stop.load(Ordering::SeqCst) {
        let Ok((stream, _)) = state.listener.accept() else {
            std::thread::sleep(Duration::from_millis(50));
            continue;
        };
        if state.stop.load(Ordering::SeqCst) {
            break;
        }
        let stream = Arc::new(stream);
        if !admit_client(&state.clients, &stream) {
            continue;
        }
        let sender = state.sender.clone();
        let wake = state.wake.clone();
        let expected = state.expected.clone();
        let timeout = state.start_timeout;
        let _ = std::thread::Builder::new()
            .name("mixjam-techno-agent-client".into())
            .spawn(move || serve(stream, &expected, &sender, &wake, timeout));
    }
}

fn serve(
    stream: Arc<TcpStream>,
    key: &str,
    requests: &mpsc::Sender<Incoming>,
    waker: &Waker,
    start_timeout: Duration,
) {
    let Ok(mut writer) = stream.try_clone() else {
        return;
    };
    let mut reader = BufReader::new(stream.as_ref());
    // The first line is the session key. Anything else ends the connection,
    // which also stops a request that another program was tricked into
    // sending, such as an HTTP form post.
    if !read_key(&mut reader, key, Instant::now() + KEY_TIMEOUT) {
        reply_error_and_close(
            &stream,
            &mut writer,
            &mut reader,
            "The session key is wrong. Send requests with the `agent` command.".into(),
        );
        return;
    }
    // A signed-in client may wait as long as it likes between requests.
    if stream.set_read_timeout(None).is_err() {
        return;
    }
    while let Some(request) = next_request(&mut reader) {
        let request = match request {
            Ok(request) => request,
            Err(error) => {
                reply_error_and_close(&stream, &mut writer, &mut reader, error);
                return;
            }
        };
        let reply = request_reply(request, requests, waker, start_timeout);
        if writeln!(writer, "{reply}").is_err() {
            return;
        }
    }
}

fn reply_error_and_close(
    stream: &TcpStream,
    writer: &mut TcpStream,
    reader: &mut BufReader<&TcpStream>,
    error: String,
) {
    let _ = writeln!(writer, "{}", encode(&Err(error)));
    let _ = writer.flush();
    let _ = stream.shutdown(std::net::Shutdown::Write);
    let deadline = Instant::now() + ERROR_DRAIN_TIMEOUT;
    let mut buf = [0_u8; 4096];
    let mut total = 0_usize;
    while total < ERROR_DRAIN_LIMIT {
        let remaining = deadline.saturating_duration_since(Instant::now());
        if stream.set_read_timeout(Some(remaining)).is_err() {
            break;
        }
        match reader.read(&mut buf) {
            Ok(0) | Err(_) => break,
            Ok(n) => total += n,
        }
    }
}

/// Read a key without giving a new timeout to each fragment of the line.
/// Keep bytes after its newline in the buffer for the first request.
pub(super) fn read_key(reader: &mut BufReader<&TcpStream>, key: &str, deadline: Instant) -> bool {
    let limit = key.len() + 2;
    let mut first = Vec::with_capacity(limit);
    loop {
        let remaining = deadline.saturating_duration_since(Instant::now());
        // Setting a zero duration returns an error for an expired deadline.
        if reader.get_ref().set_read_timeout(Some(remaining)).is_err() {
            return false;
        }
        let Ok(bytes) = reader.fill_buf() else {
            return false;
        };
        let newline = bytes.iter().position(|&byte| byte == b'\n');
        let count = newline.map_or(bytes.len(), |index| index + 1);
        if count == 0 || first.len() + count > limit {
            return false;
        }
        first.extend_from_slice(&bytes[..count]);
        reader.consume(count);
        if newline.is_some() {
            first.pop();
            return Instant::now() < deadline
                && first.strip_suffix(b"\r").unwrap_or(&first) == key.as_bytes();
        }
    }
}

fn decode_request_line(raw: &[u8]) -> Option<Result<Request, String>> {
    if raw.len() as u64 == MAX_REQUEST_BYTES && !raw.ends_with(b"\n") {
        return Some(Err("The request is too long.".into()));
    }
    let line = match std::str::from_utf8(raw) {
        Ok(line) => line,
        Err(error) => return Some(Err(format!("Invalid request: {error}"))),
    };
    if line.trim().is_empty() {
        return None;
    }
    Some(serde_json::from_str::<Request>(line).map_err(|error| format!("Invalid request: {error}")))
}

fn next_request(reader: &mut impl BufRead) -> Option<Result<Request, String>> {
    loop {
        let mut raw = Vec::new();
        match (&mut *reader)
            .take(MAX_REQUEST_BYTES)
            .read_until(b'\n', &mut raw)
        {
            Ok(0) | Err(_) => return None,
            Ok(_) => {}
        }
        if let Some(result) = decode_request_line(&raw) {
            return Some(result);
        }
    }
}

fn request_reply(
    request: Request,
    requests: &mpsc::Sender<Incoming>,
    waker: &Waker,
    start_timeout: Duration,
) -> String {
    let (reply, replies) = mpsc::channel();
    let claimed = Arc::new(AtomicBool::new(false));
    let queued = requests.send(Incoming {
        request,
        claimed: claimed.clone(),
        reply,
    });
    if let Ok(waker) = waker.lock()
        && let Some(wake) = waker.as_ref()
    {
        wake();
    }
    if queued.is_err() {
        return encode(&Err("The application closed before it replied.".into()));
    }
    match wait_for_reply(replies, &claimed, start_timeout) {
        Ok(reply) => reply,
        Err(error) => encode(&Err(error.into())),
    }
}

fn wait_for_reply(
    replies: mpsc::Receiver<String>,
    claimed: &AtomicBool,
    start_timeout: Duration,
) -> Result<String, &'static str> {
    loop {
        match replies.recv_timeout(start_timeout) {
            Ok(reply) => return Ok(reply),
            Err(mpsc::RecvTimeoutError::Disconnected) => {
                return Err("The application closed before it replied.");
            }
            // The window has the request and reports when it is done.
            Err(mpsc::RecvTimeoutError::Timeout) if claimed.swap(true, Ordering::SeqCst) => {}
            Err(mpsc::RecvTimeoutError::Timeout) => {
                return Err("The window did not take the request. Restore it if it is minimized.");
            }
        }
    }
}

#[cfg(test)]
mod request_tests {
    use super::*;

    #[test]
    fn blank_lines_respect_the_request_size_limit() {
        let mut blank = "\u{2003}\n".as_bytes();
        assert!(next_request(&mut blank).is_none());

        let long = vec![b' '; MAX_REQUEST_BYTES as usize + 1];
        assert!(matches!(
            next_request(&mut long.as_slice()),
            Some(Err(error)) if error == "The request is too long."
        ));
    }
}
