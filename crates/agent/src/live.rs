//! The live channel: one WebSocket to the hub, opened by this agent, for a sample every second while somebody
//! looks at Temuku. The hub can only switch that on and off. Anything else it sends ends the connection, so a
//! hub in the wrong hands still cannot make this server do anything. Normal reports do not depend on this.
use crate::{gzip, sample::Sampler, REJECTED_RETRY};
use temuku_proto::{LIVE_FAST, LIVE_NORMAL};
use rustls::{pki_types::ServerName, ClientConfig, ClientConnection, RootCertStore, StreamOwned};
use std::{
    io::{self, ErrorKind, Read, Write},
    net::{TcpStream, ToSocketAddrs},
    sync::Arc,
    thread::{self, sleep},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use tungstenite::{
    client::{client_with_config, IntoClientRequest},
    http::{HeaderValue, Uri},
    protocol::WebSocketConfig,
    Error, HandshakeError, Message, WebSocket,
};

const IO_TIMEOUT: Duration = Duration::from_secs(10);
const PACE: Duration = Duration::from_secs(1);
/// The hub pings every 20 seconds.
const SILENCE: Duration = Duration::from_secs(60);
const FIRST_RETRY: Duration = Duration::from_secs(2);
const MAX_RETRY: Duration = Duration::from_secs(60);
/// The hub has only two short words to say.
const MAX_MESSAGE: usize = 1024;
const MAX_PER_MINUTE: u32 = 120;
/// Far above the few hundred bytes a minute of pings and signals, and above a TLS handshake.
const MAX_BYTES_PER_MINUTE: usize = 256 * 1024;

trait Stream: Read + Write {}
impl<T: Read + Write> Stream for T {}
type Socket = WebSocket<Box<dyn Stream>>;

/// Ends a connection that receives too much. Counting messages is not enough: a message can consist of
/// endless empty fragments, and the WebSocket library waits for its end without returning.
struct Metered {
    tcp: TcpStream,
    since: Instant,
    bytes: usize,
}

impl Read for Metered {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let n = self.tcp.read(buf)?;
        if self.since.elapsed() > Duration::from_secs(60) {
            (self.since, self.bytes) = (Instant::now(), 0);
        }
        self.bytes += n;
        if self.bytes > MAX_BYTES_PER_MINUTE { Err(ErrorKind::QuotaExceeded.into()) } else { Ok(n) }
    }
}

impl Write for Metered {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.tcp.write(buf)
    }
    fn flush(&mut self) -> io::Result<()> {
        self.tcp.flush()
    }
}

#[derive(Debug, PartialEq)]
enum End {
    /// The network or a restart of the hub.
    Lost(String),
    /// Trying again soon would not help.
    Refused(String),
}

fn lost(e: impl ToString) -> End {
    End::Lost(e.to_string())
}

pub fn start(hub: String, token: String) {
    let run = move || {
        let mut sampler = None;
        let mut wait = FIRST_RETRY;
        let mut last = String::new();
        loop {
            let opened = Instant::now();
            let end = match connect(&hub, &token) {
                Ok((mut ws, tcp)) => {
                    if !last.is_empty() {
                        eprintln!("live channel is back");
                        last.clear();
                    }
                    follow(&mut ws, &tcp, &mut sampler)
                }
                Err(end) => end,
            };
            // Only a connection that held counts as a success: two agents with one token keep ending each other's.
            if opened.elapsed() > SILENCE {
                wait = FIRST_RETRY;
            }
            let (why, pause) = match end {
                End::Lost(why) => (why, wait),
                End::Refused(why) => (why, REJECTED_RETRY),
            };
            if why != last {
                eprintln!("live channel closed: {why}. Normal reports go on");
                last = why;
            }
            // Spread out, so that a hub that restarts is not met by every agent at once.
            let spread = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.subsec_millis());
            sleep(pause + pause * spread / 1000);
            wait = (wait * 2).min(MAX_RETRY);
        }
    };
    if let Err(e) = thread::Builder::new().name("live".into()).spawn(run) {
        eprintln!("live channel is off: {e}");
    }
}

fn connect(hub: &str, token: &str) -> Result<(Socket, TcpStream), End> {
    // check_hub() already made sure that this is http or https.
    let (scheme, rest) = hub.split_once("://").unwrap_or_default();
    let https = !scheme.eq_ignore_ascii_case("http");
    let uri: Uri = format!("{}://{rest}/api/agent/live", if https { "wss" } else { "ws" }).parse().map_err(lost)?;
    let host = uri.host().unwrap_or_default().trim_matches(['[', ']']).to_string();
    let port = uri.port_u16().unwrap_or(if https { 443 } else { 80 });
    let tcp = (host.as_str(), port)
        .to_socket_addrs()
        .map_err(lost)?
        .find_map(|a| TcpStream::connect_timeout(&a, IO_TIMEOUT).ok())
        .ok_or_else(|| lost("cannot reach the hub"))?;
    tcp.set_read_timeout(Some(IO_TIMEOUT)).map_err(lost)?;
    tcp.set_write_timeout(Some(IO_TIMEOUT)).map_err(lost)?;
    tcp.set_nodelay(true).map_err(lost)?;
    let plain = Metered { tcp: tcp.try_clone().map_err(lost)?, since: Instant::now(), bytes: 0 };
    let stream: Box<dyn Stream> = if https { Box::new(tls(host, plain)?) } else { Box::new(plain) };

    let mut request = uri.into_client_request().map_err(lost)?;
    let mut auth = HeaderValue::from_str(&format!("Bearer {token}")).map_err(lost)?;
    auth.set_sensitive(true);
    request.headers_mut().insert("Authorization", auth);
    request.headers_mut().insert("User-Agent", HeaderValue::from_static(concat!("temuku-agent/", env!("CARGO_PKG_VERSION"))));
    let limits = WebSocketConfig::default()
        .read_buffer_size(4096)
        .write_buffer_size(0)
        .max_message_size(Some(MAX_MESSAGE))
        .max_frame_size(Some(MAX_MESSAGE));
    // Redirects are not followed, so the token goes to this one host only.
    match client_with_config(request, stream, Some(limits)) {
        Ok((ws, _)) => Ok((ws, tcp)),
        Err(HandshakeError::Failure(Error::Http(answer))) => match answer.status().as_u16() {
            // Not 404: a proxy answers that while the hub restarts.
            code @ (401 | 403 | 426) => Err(End::Refused(format!("the hub answered {code}"))),
            code => Err(lost(format!("the hub answered {code}"))),
        },
        Err(HandshakeError::Failure(e)) => Err(lost(e)),
        Err(HandshakeError::Interrupted(_)) => Err(lost("the hub did not answer in time")),
    }
}

/// The same public roots as the https reports.
fn tls(host: String, tcp: Metered) -> Result<StreamOwned<ClientConnection, Metered>, End> {
    let roots = RootCertStore { roots: webpki_roots::TLS_SERVER_ROOTS.to_vec() };
    let config = ClientConfig::builder_with_provider(Arc::new(rustls::crypto::aws_lc_rs::default_provider()))
        .with_safe_default_protocol_versions()
        .map_err(lost)?
        .with_root_certificates(roots)
        .with_no_client_auth();
    let name = ServerName::try_from(host).map_err(lost)?;
    Ok(StreamOwned::new(ClientConnection::new(Arc::new(config), name).map_err(lost)?, tcp))
}

/// Returns when the connection ended. `tcp` is the socket below `ws`, for its read timeout.
fn follow(ws: &mut Socket, tcp: &TcpStream, sampler: &mut Option<Sampler>) -> End {
    let mut next: Option<Instant> = None;
    let mut heard = Instant::now();
    let (mut minute, mut messages) = (Instant::now(), 0);
    loop {
        let wait = match (next, sampler.as_mut()) {
            (Some(at), Some(s)) if at <= Instant::now() => {
                // Counted from now, so a slow network never causes a burst.
                next = Some(Instant::now() + PACE);
                let sent = gzip(&s.sample()).map_err(lost).and_then(|b| ws.send(Message::binary(b)).map_err(lost));
                if let Err(end) = sent {
                    return end;
                }
                continue;
            }
            (Some(at), _) => at.saturating_duration_since(Instant::now()),
            (None, _) => SILENCE.saturating_sub(heard.elapsed()),
        };
        if heard.elapsed() >= SILENCE {
            return lost("the hub went silent");
        }
        // A timeout of zero is not allowed.
        if let Err(e) = tcp.set_read_timeout(Some(wait.max(Duration::from_millis(1)))) {
            return lost(e);
        }
        let message = match ws.read() {
            Ok(message) => message,
            Err(Error::Io(e)) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => continue,
            Err(Error::Io(e)) if e.kind() == ErrorKind::QuotaExceeded => return End::Refused("the hub sent more than it may".into()),
            Err(Error::Capacity(_)) => return End::Refused("the hub sent more than it may".into()),
            Err(Error::ConnectionClosed) => return lost("the hub closed it"),
            Err(e) => return lost(e),
        };
        heard = Instant::now();
        if minute.elapsed() > Duration::from_secs(60) {
            (minute, messages) = (heard, 0);
        }
        messages += 1;
        if messages > MAX_PER_MINUTE {
            return End::Refused("the hub sent more than it may".into());
        }
        match message {
            Message::Text(t) if t.as_str() == LIVE_FAST => {
                if next.is_none() {
                    // Rates need a sample to compare with.
                    sampler.get_or_insert_with(|| Sampler::new(PACE.as_secs() as u32)).sample();
                    next = Some(heard + PACE);
                }
            }
            Message::Text(t) if t.as_str() == LIVE_NORMAL => next = None,
            Message::Ping(_) | Message::Pong(_) => {}
            Message::Close(_) => return lost("the hub closed it"),
            _ => return End::Refused("the hub sent something that is not part of the protocol".into()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;

    /// Runs the agent's side against a hub that behaves as `hub` says.
    fn against(hub: impl FnOnce(WebSocket<TcpStream>) + Send + 'static) -> End {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let hub = thread::spawn(move || hub(tungstenite::accept(listener.accept().unwrap().0).unwrap()));
        let (mut ws, tcp) = connect(&url, "tmk_test").unwrap();
        let end = follow(&mut ws, &tcp, &mut None);
        drop((ws, tcp));
        hub.join().unwrap();
        end
    }

    /// Reads until the agent is gone; counts the samples.
    fn samples(ws: &mut WebSocket<TcpStream>) -> usize {
        std::iter::from_fn(|| ws.read().ok()).filter(Message::is_binary).count()
    }

    #[test]
    fn a_hub_cannot_send_commands() {
        for bad in [
            Message::text("rm -rf /"),
            Message::text(r#"{"run":"id"}"#),
            Message::text("fast; id"),
            Message::text("FAST"),
            Message::text(""),
            Message::binary(&b"fast"[..]),
            Message::text("x".repeat(MAX_MESSAGE + 1)),
        ] {
            let end = against(move |mut ws| {
                let _ = ws.send(bad);
                assert_eq!(samples(&mut ws), 0);
            });
            assert!(matches!(end, End::Refused(_)), "{end:?}");
        }
    }

    #[test]
    fn asking_often_is_not_faster_and_a_flood_ends_it() {
        let end = against(|mut ws| {
            for _ in 0..50 {
                ws.send(Message::text(LIVE_FAST)).unwrap();
            }
            let start = Instant::now();
            for _ in 0..3 {
                assert!(ws.read().unwrap().is_binary());
            }
            assert!(start.elapsed() > Duration::from_millis(2500), "{:?}", start.elapsed());
            ws.send(Message::text(LIVE_NORMAL)).unwrap();
            for _ in 0..MAX_PER_MINUTE {
                let _ = ws.send(Message::Ping(Default::default()));
            }
            assert!(samples(&mut ws) <= 1);
        });
        assert!(matches!(end, End::Refused(_)), "{end:?}");
    }

    #[test]
    fn endless_fragments_end_it() {
        let start = Instant::now();
        let end = against(|mut ws| {
            // A text that never finishes, in empty pieces.
            let tcp = ws.get_mut();
            let _ = tcp.write_all(&[0x01, 0]);
            while tcp.write_all(&[0; 4096]).is_ok() {}
        });
        assert!(matches!(end, End::Refused(_)), "{end:?}");
        assert!(start.elapsed() < Duration::from_secs(10), "{:?}", start.elapsed());
    }

    #[test]
    fn a_restarting_hub_is_retried_soon() {
        assert!(matches!(against(|mut ws| drop(ws.close(None))), End::Lost(_)));
        assert!(matches!(against(drop), End::Lost(_)));
    }

    #[test]
    fn redirects_and_refusals() {
        for (answer, refused) in [("302 Found\r\nLocation: http://127.0.0.1:9/", false), ("401 Unauthorized", true), ("404 Not Found", false), ("503 Busy", false)] {
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            let url = format!("http://{}", listener.local_addr().unwrap());
            let hub = thread::spawn(move || {
                let mut s = listener.accept().unwrap().0;
                let n = s.read(&mut [0; 4096]).unwrap();
                write!(s, "HTTP/1.1 {answer}\r\nContent-Length: 0\r\n\r\n").unwrap();
                n
            });
            let end = connect(&url, "tmk_test").err().unwrap();
            assert_eq!(matches!(end, End::Refused(_)), refused, "{end:?}");
            assert!(hub.join().unwrap() > 0);
        }
    }
}
