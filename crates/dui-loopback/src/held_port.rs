//! A port for tests in which a server goes and comes back. The tests of `dui-render-browserless`
//! read this file too.
use rustix::net::{AddressFamily, SocketFlags, SocketType, bind, listen, socket_with, sockopt};
use std::{
    net::{IpAddr, SocketAddr, TcpListener},
    os::fd::OwnedFd,
};

/// A free port that stays with its test. Sockets that never listen keep it, so a connection is
/// refused while no server runs, and no other program or outgoing connection gets the port.
pub struct HeldPort {
    pub number: u16,
    _held: Vec<OwnedFd>,
}

impl HeldPort {
    /// A port that is free at each of these addresses.
    pub fn at(addresses: &[IpAddr]) -> Self {
        // The number that is free at the first address can be taken at the next one.
        (0..100)
            .find_map(|_| Self::take(addresses))
            .expect("a free port")
    }

    fn take(addresses: &[IpAddr]) -> Option<Self> {
        let mut number = 0;
        let mut held = Vec::new();
        for &address in addresses {
            let holder = tcp(address);
            bind(&holder, &SocketAddr::new(address, number)).ok()?;
            // Only now: before `bind`, this would share the port of another test.
            sockopt::set_socket_reuseport(&holder, true).expect("shared port");
            let own = rustix::net::getsockname(&holder).expect("address");
            number = SocketAddr::try_from(own).expect("internet address").port();
            held.push(holder);
        }
        Some(Self {
            number,
            _held: held,
        })
    }

    /// Starts to listen at one of the addresses. Drop the listener to refuse connections again.
    pub fn listen(&self, address: IpAddr) -> TcpListener {
        let server = tcp(address);
        sockopt::set_socket_reuseport(&server, true).expect("shared port");
        bind(&server, &SocketAddr::new(address, self.number)).expect("held port");
        listen(&server, 128).expect("listen");
        server.into()
    }
}

fn tcp(address: IpAddr) -> OwnedFd {
    let family = match address {
        IpAddr::V4(_) => AddressFamily::INET,
        IpAddr::V6(_) => AddressFamily::INET6,
    };
    // A program that another test starts must not keep the port.
    #[cfg(not(target_vendor = "apple"))]
    let flags = SocketFlags::CLOEXEC;
    #[cfg(target_vendor = "apple")]
    let flags = SocketFlags::empty();
    let socket = socket_with(family, SocketType::STREAM, flags, None).expect("socket");
    #[cfg(target_vendor = "apple")]
    rustix::io::fcntl_setfd(&socket, rustix::io::FdFlags::CLOEXEC).expect("close on exec");
    socket
}
