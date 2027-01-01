//! Which server on this computer is meant. Two servers can share a port: one at 127.0.0.1, the
//! other at `[::1]`.

use std::{
    collections::BTreeMap,
    fmt,
    io::{Error, ErrorKind},
    net::{IpAddr, Ipv4Addr, Ipv6Addr, TcpStream},
    sync::{Mutex, PoisonError},
    time::{Duration, Instant},
};

const V4: IpAddr = IpAddr::V4(Ipv4Addr::LOCALHOST);
const V6: IpAddr = IpAddr::V6(Ipv6Addr::LOCALHOST);

/// How long an answer to [`Server::listens`] may take on this computer.
const PROBE: Duration = Duration::from_millis(500);
/// How long nobody listens at the address of `localhost` before the other one is tried. A server
/// that is started again mostly comes back to its address, and the other one can belong to another
/// server.
const RESTART: Duration = Duration::from_secs(10);

/// The address that answered as `localhost`, by port. All later requests go to it.
static ANSWERED: Mutex<BTreeMap<u16, Answered>> = Mutex::new(BTreeMap::new());

struct Answered {
    address: IpAddr,
    /// Since when nobody listens there.
    gone: Option<Instant>,
}

/// A server on this computer under the name that it was given.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Server {
    name: Name,
    port: u16,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Name {
    Address(IpAddr),
    /// Either address.
    Localhost,
}

impl Name {
    const ALL: [Self; 3] = [Self::Localhost, Self::Address(V4), Self::Address(V6)];
}

impl fmt::Display for Name {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Address(IpAddr::V4(address)) => write!(formatter, "{address}"),
            Self::Address(IpAddr::V6(address)) => write!(formatter, "[{address}]"),
            Self::Localhost => formatter.write_str("localhost"),
        }
    }
}

/// The host and the port, as a request names them.
impl fmt::Display for Server {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}:{}", self.name, self.port)
    }
}

impl Server {
    /// The server at `port` of 127.0.0.1, where dui itself listens.
    #[must_use]
    pub fn own(port: u16) -> Self {
        Self {
            name: Name::Address(V4),
            port,
        }
    }

    /// The server that a URL names with `host`; nothing for a host that is not this computer.
    #[must_use]
    pub fn named(host: &str, port: u16) -> Option<Self> {
        let name = Name::ALL
            .into_iter()
            .find(|name| name.to_string() == host)?;
        Some(Self { name, port })
    }

    /// Its address. That of `localhost` is known once it answered.
    #[must_use]
    pub fn address(&self) -> Option<IpAddr> {
        match self.name {
            Name::Address(address) => Some(address),
            Name::Localhost => answered().get(&self.port).map(|known| known.address),
        }
    }

    /// Whether somebody accepts connections there. This sends no request.
    #[must_use]
    pub fn listens(self) -> bool {
        self.connect(Some(Instant::now() + PROBE)).is_ok()
    }

    pub(crate) fn connect(self, deadline: Option<Instant>) -> std::io::Result<TcpStream> {
        self.connect_at(Instant::now(), deadline)
    }

    fn connect_at(self, now: Instant, deadline: Option<Instant>) -> std::io::Result<TcpStream> {
        let open = |address: IpAddr| match deadline {
            Some(end) => {
                TcpStream::connect_timeout(&(address, self.port).into(), super::remaining(end)?)
            }
            None => TcpStream::connect((address, self.port)),
        };
        if let Some(address) = self.address() {
            let stream = open(address);
            if self.name != Name::Localhost || !self.is_gone(stream.as_ref().err(), now) {
                return stream;
            }
            let other = if address == V4 { V6 } else { V4 };
            let stream = open(other)?;
            let gone = None;
            let address = other;
            answered().insert(self.port, Answered { address, gone });
            return Ok(stream);
        }
        let stream = open(V4).or_else(|_| open(V6))?;
        let address = stream.peer_addr()?.ip();
        // Another thread may have been first.
        let first = Answered {
            address,
            gone: None,
        };
        let address = answered().entry(self.port).or_insert(first).address;
        if stream.peer_addr()?.ip() == address {
            return Ok(stream);
        }
        open(address)
    }

    /// Whether nobody has listened at the known address for long, now that a connection ended with
    /// `error` or began.
    fn is_gone(self, error: Option<&Error>, now: Instant) -> bool {
        let mut answered = answered();
        let Some(known) = answered.get_mut(&self.port) else {
            return false;
        };
        if error.is_none_or(|error| error.kind() != ErrorKind::ConnectionRefused) {
            known.gone = None;
            return false;
        }
        now.duration_since(*known.gone.get_or_insert(now)) >= RESTART
    }

    /// The path of `location` when it is on this server.
    pub(crate) fn path_of(self, location: &str) -> Option<String> {
        let path = Name::ALL
            .into_iter()
            .filter(|name| self.is_also(*name))
            .find_map(|name| location.strip_prefix(&format!("http://{name}:{}", self.port)))
            .unwrap_or(location);
        path.starts_with('/').then(|| path.to_owned())
    }

    fn is_also(self, name: Name) -> bool {
        match name {
            // dui knows one server at this port.
            Name::Localhost => true,
            Name::Address(address) => self.address() == Some(address),
        }
    }
}

fn answered() -> std::sync::MutexGuard<'static, BTreeMap<u16, Answered>> {
    ANSWERED.lock().unwrap_or_else(PoisonError::into_inner)
}

#[cfg(all(test, unix))]
mod port_tests {
    use super::*;
    use crate::{get, held_port::HeldPort};
    use std::{
        io::{BufRead as _, BufReader, Write as _},
        net::TcpListener,
        thread,
    };

    /// Answers every request with `name` and the host that the request names.
    fn serve(name: &'static str, listener: TcpListener) {
        thread::spawn(move || {
            for mut stream in listener.incoming().flatten() {
                let lines = BufReader::new(stream.try_clone().expect("stream")).lines();
                let lines = lines
                    .map_while(Result::ok)
                    .take_while(|line| !line.is_empty());
                let head: Vec<_> = lines.collect();
                let host = head.iter().find_map(|line| line.strip_prefix("Host: "));
                let text = format!("{name} as {}", host.unwrap_or_default());
                let answer = format!(
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n{text}",
                    text.len()
                );
                stream.write_all(answer.as_bytes()).unwrap_or_default();
            }
        });
    }

    /// Two servers at one port. Nothing where the computer has no IPv6.
    fn two_servers() -> Option<(HeldPort, TcpListener, TcpListener)> {
        TcpListener::bind((V6, 0)).ok()?;
        let port = HeldPort::at(&[V4, V6]);
        let (first, second) = (port.listen(V4), port.listen(V6));
        Some((port, first, second))
    }

    #[test]
    fn a_held_port_refuses_connections_and_is_not_given_to_another() {
        let port = HeldPort::at(&[V4]);
        let address = (V4, port.number);
        let refused = || {
            let error = TcpStream::connect(address).expect_err("nobody listens");
            assert_eq!(error.kind(), ErrorKind::ConnectionRefused);
            let error = TcpListener::bind(address).expect_err("the port is held");
            assert_eq!(error.kind(), ErrorKind::AddrInUse);
        };
        refused();
        for _ in 0..3 {
            let server = port.listen(V4);
            let page = TcpStream::connect(address).expect("a server");
            // The server closes first, so its side of the connection stays for a while.
            drop(server.accept().expect("a page"));
            drop((server, page));
            refused();
        }
    }

    fn text(host: &str, port: u16) -> String {
        let server = Server::named(host, port).expect("this computer");
        let answer = get(server, "/", "document").expect("an answer");
        String::from_utf8(answer.body).expect("text")
    }

    #[test]
    fn each_address_of_a_port_has_its_own_server() {
        let Some((held, first, second)) = two_servers() else {
            return;
        };
        let port = held.number;
        serve("first", first);
        serve("second", second);
        assert_eq!(text("[::1]", port), format!("second as [::1]:{port}"));
        assert_eq!(
            text("127.0.0.1", port),
            format!("first as 127.0.0.1:{port}")
        );
    }

    #[test]
    fn localhost_stays_with_the_address_that_answered() {
        let Some((held, first, second)) = two_servers() else {
            return;
        };
        let port = held.number;
        drop(first);
        serve("second", second);
        let server = Server::named("localhost", port).expect("this computer");
        assert_eq!(server.address(), None);
        assert_eq!(
            text("localhost", port),
            format!("second as localhost:{port}")
        );
        assert_eq!(server.address(), Some(V6));
        serve("first", held.listen(V4));
        assert_eq!(
            text("localhost", port),
            format!("second as localhost:{port}")
        );
        assert_eq!(
            text("127.0.0.1", port),
            format!("first as 127.0.0.1:{port}")
        );
    }

    #[test]
    fn localhost_is_looked_for_again_once_its_server_is_gone_for_long() {
        let Some((held, first, second)) = two_servers() else {
            return;
        };
        let port = held.number;
        let localhost = Server::named("localhost", port).expect("this computer");
        let named = Server::named("127.0.0.1", port).expect("this computer");
        let start = Instant::now();
        let connects = |server: Server, seconds| {
            let stream = server.connect_at(start + Duration::from_secs(seconds), None);
            stream.ok().map(|_| localhost.address())
        };
        assert_eq!(connects(localhost, 0), Some(Some(V4)));
        drop(first);
        assert_eq!(connects(localhost, 1), None);
        assert_eq!(connects(localhost, 10), None);
        assert_eq!(connects(named, 11), None);
        assert_eq!(localhost.address(), Some(V4));
        assert_eq!(connects(localhost, 11), Some(Some(V6)));
        assert_eq!(connects(named, 12), None);
        // A short absence starts the time anew.
        drop(second);
        assert_eq!(connects(localhost, 13), None);
        let (_first, second) = (held.listen(V4), held.listen(V6));
        assert_eq!(connects(localhost, 22), Some(Some(V6)));
        drop(second);
        assert_eq!(connects(localhost, 24), None);
        assert_eq!(connects(localhost, 34), Some(Some(V4)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_redirect_stays_on_the_server() {
        let server = Server::named("[::1]", 5173).expect("this computer");
        let path = |location| server.path_of(location);
        assert_eq!(path("/home").as_deref(), Some("/home"));
        assert_eq!(path("http://[::1]:5173/home").as_deref(), Some("/home"));
        assert_eq!(path("http://localhost:5173/home").as_deref(), Some("/home"));
        assert_eq!(path("http://127.0.0.1:5173/home"), None);
        assert_eq!(path("http://example.org/home"), None);
    }

    #[test]
    fn no_other_computer_is_named() {
        for host in [
            "example.org",
            "localhost.example.org",
            "192.168.0.1",
            "::1",
            "",
        ] {
            assert_eq!(Server::named(host, 80), None, "{host}");
        }
    }
}
