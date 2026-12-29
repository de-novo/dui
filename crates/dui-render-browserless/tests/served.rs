//! Real loopback replies and the same bounded worker as the CLI.
use dui_ports::{BrowserlessExecutionJob, Renderer};
use dui_render_browserless::BrowserlessRenderer;
use serde_json::{Value, json};
use std::{
    fs,
    io::{BufRead, BufReader, Write},
    net::{TcpListener, TcpStream},
    path::Path,
    thread,
    time::Duration,
};
#[path = "served/modules.rs"]
mod modules;
#[path = "served/places.rs"]
mod places;

type File<'a> = (&'a str, &'a str, &'a str);
fn open(page: &str, files: &[File<'_>], project: Option<&Path>) -> (Value, Vec<String>) {
    let server = TcpListener::bind("127.0.0.1:0").expect("loopback");
    let address = server.local_addr().expect("address");
    let root = tempfile::tempdir().expect("served scratch");
    let html = root.path().join("index.html");
    fs::write(&html, "").expect("input");
    let job = BrowserlessExecutionJob {
        served: true,
        served_address: Some(address.ip()),
        base_url: format!("http://{address}/"),
        artifact_root: root.path().into(),
        html,
        project_root: project.map(Path::to_owned),
        state: json!({}),
        ..BrowserlessExecutionJob::default()
    };
    thread::scope(|scope| {
        let host=scope.spawn(move||{
            let mut asked=Vec::new();
            for incoming in server.incoming(){
                let mut socket=incoming.expect("connection");
                socket.set_read_timeout(Some(Duration::from_secs(5))).expect("request deadline");
                socket.set_write_timeout(Some(Duration::from_secs(5))).expect("response deadline");
                let mut lines=BufReader::new(&socket).lines();
                let Some(Ok(line))=lines.next() else{break};
                let url=line.split_whitespace().nth(1).expect("request target");
                for header in lines {if header.expect("header").is_empty(){break;}}
                asked.push(url.to_owned());
                let (status,mime,body)=if url=="/"{(200,"text/html",page)}
                    else if let Some((_,mime,body))=files.iter().find(|(path,..)|*path==url){(200,*mime,*body)}
                    else{(404,"text/plain","missing")};
                write!(socket,"HTTP/1.1 {status} Reply\r\nConnection: close\r\nContent-Type: {mime}\r\nContent-Length: {}\r\n\r\n{body}",body.len()).expect("response");
            }
            asked
        });
        let result = BrowserlessRenderer::new().execute_browserless(&job);
        // Wake accept with an empty, closed connection even on worker failure.
        drop(TcpStream::connect(address).expect("stop server"));
        let asked = host.join().expect("requests");
        (result.expect("served worker").output, asked)
    })
}
