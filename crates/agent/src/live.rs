//! The live channel: one WebSocket to the hub, opened by this agent, for a sample every second while somebody
//! looks at Temuku. The hub can only switch that on and off. Anything else it sends ends the connection, so a
//! hub in the wrong hands still cannot make this server do anything. Normal reports do not depend on this.
use crate::{gzip, sample::Sampler};
use temuku_link::{lost, read, stay, too_much, Door, End, Message, Socket, SILENCE};
use temuku_proto::{LIVE_FAST, LIVE_NORMAL};
use std::{
    net::TcpStream,
    thread,
    time::{Duration, Instant},
};

const PACE: Duration = Duration::from_secs(1);
const MAX_PER_MINUTE: u32 = 120;
const LIVE: Door = Door {
    path: "/api/agent/live",
    user_agent: concat!("temuku-agent/", env!("CARGO_PKG_VERSION")),
    // The hub has only two short words to say.
    max_message: 1024,
    // Far above the few hundred bytes a minute of pings and signals, and above a TLS handshake.
    max_bytes_per_minute: 256 * 1024,
};

pub fn start(hub: String, token: String) {
    let run = move || {
        let mut sampler = None;
        stay(&hub, &token, &LIVE, "live channel, which only adds to the normal reports,", |ws, tcp| follow(ws, tcp, &mut sampler))
    };
    if let Err(e) = thread::Builder::new().name("live".into()).spawn(run) {
        eprintln!("live channel is off: {e}");
    }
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
        let message = match read(ws, tcp, wait) {
            Ok(Some(message)) => message,
            Ok(None) => continue,
            Err(end) => return end,
        };
        heard = Instant::now();
        if minute.elapsed() > Duration::from_secs(60) {
            (minute, messages) = (heard, 0);
        }
        messages += 1;
        if messages > MAX_PER_MINUTE {
            return too_much();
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
            _ => return End::Refused("the hub sent something that is not part of the protocol".into()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{io::Write, net::TcpListener};
    use tungstenite::WebSocket;

    /// Runs the agent's side against a hub that behaves as `hub` says.
    fn against(hub: impl FnOnce(WebSocket<TcpStream>) + Send + 'static) -> End {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let hub = thread::spawn(move || hub(tungstenite::accept(listener.accept().unwrap().0).unwrap()));
        let (mut ws, tcp) = temuku_link::connect(&url, "tmk_test", &LIVE).unwrap();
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
            Message::text("x".repeat(LIVE.max_message + 1)),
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
}
