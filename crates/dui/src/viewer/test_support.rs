//! Fixtures shared by the unit tests of these modules.

use crate::viewer::{
    assets::ViewerAssets,
    server::handle_connection,
    state::{ViewerState, new_state},
};
use std::{
    io::{Read, Write},
    net::{Ipv4Addr, TcpListener, TcpStream},
    path::PathBuf,
    sync::{Arc, Mutex},
};

pub(super) fn get(state: &Arc<Mutex<ViewerState>>, assets: &ViewerAssets, path: &str) -> String {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).expect("listen");
    let mut client = TcpStream::connect(listener.local_addr().expect("addr")).expect("connect");
    write!(client, "GET {path} HTTP/1.1\r\nHost: localhost\r\n\r\n").expect("request");
    let (server, _) = listener.accept().expect("accept");
    handle_connection(server, state.clone(), assets.clone());
    let mut response = String::new();
    client.read_to_string(&mut response).expect("response");
    response
}

pub(super) fn state(paths: Vec<PathBuf>) -> Arc<Mutex<ViewerState>> {
    Arc::new(Mutex::new(new_state(
        paths,
        false,
        tempfile::tempdir().expect("cache"),
    )))
}
