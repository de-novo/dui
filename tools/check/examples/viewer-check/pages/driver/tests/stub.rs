//! Test child for the real process driver. No server or browser is started.
use std::{env, fs, process, thread, time::Duration};

fn main() {
    let exe = env::current_exe().expect("executable");
    let mode = fs::read_to_string(exe.with_extension("mode")).expect("mode");
    let args: Vec<_> = env::args_os().skip(1).collect();
    match mode.as_str() {
        #[cfg(any(target_os = "linux", target_os = "macos"))]
        "descendant" => {
            use std::io::{BufRead, BufReader, Write};
            let lock = exe.with_extension("held");
            if args.first().is_some_and(|arg| arg == "hold") {
                let file = fs::File::create(lock).expect("marker");
                file.lock().expect("lock");
                println!("ready");
                std::io::stdout().flush().expect("signal");
                thread::sleep(Duration::from_secs(5));
                return;
            }
            // Leave the helper in the process group after this direct child exits.
            let mut helper = process::Command::new(&exe)
                .arg("hold")
                .stdout(process::Stdio::piped())
                .spawn()
                .expect("descendant");
            let mut ready = String::new();
            BufReader::new(helper.stdout.take().expect("pipe"))
                .read_line(&mut ready)
                .expect("readiness");
            assert_eq!(ready.trim(), "ready");
            println!("{{}}");
        }
        "stall" => thread::sleep(Duration::from_secs(15)),
        "stdout" => print!("{}", "x".repeat(8192)),
        "stderr" => eprint!("{}", "x".repeat(8192)),
        "broken" => print!("{{"),
        _ if args[0] == "map" => {
            let home = env::var_os("HOME").expect("isolated HOME");
            fs::write(exe.with_extension("home"), home.as_encoded_bytes()).expect("home");
            fs::write(exe.with_extension("project"), args[1].as_encoded_bytes()).expect("project");
            println!(r#"{{"coverage":{{"attempted":2,"verified":2}},"output":"."}}"#);
            if mode == "failure" {
                eprintln!("capture failed");
                process::exit(3);
            }
            if mode == "partial" {
                process::exit(5);
            }
        }
        _ => {
            assert_eq!(args[0], "audit");
            assert!(std::path::Path::new(&args[3]).is_file());
            println!(
                r#"{{"designAudit":{{"status":"passed","auditedCells":2,"findings":[],"unverified":[]}}}}"#
            );
            if mode == "audit-failure" {
                process::exit(2);
            }
        }
    }
}
