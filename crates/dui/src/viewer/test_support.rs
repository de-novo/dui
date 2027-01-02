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
    get_with_headers(state, assets, path, "Host: {addr}\r\n")
}

pub(super) fn get_with_headers(
    state: &Arc<Mutex<ViewerState>>,
    assets: &ViewerAssets,
    path: &str,
    headers: &str,
) -> String {
    request_with_headers(state, assets, "GET", path, headers)
}

pub(super) fn request_with_headers(
    state: &Arc<Mutex<ViewerState>>,
    assets: &ViewerAssets,
    method: &str,
    path: &str,
    headers: &str,
) -> String {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).expect("listen");
    let addr = listener.local_addr().expect("addr");
    let mut client = TcpStream::connect(addr).expect("connect");
    let headers = headers
        .replace("{addr}", &addr.to_string())
        .replace("{port}", &addr.port().to_string());
    write!(client, "{method} {path} HTTP/1.1\r\n{headers}\r\n").expect("request");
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
