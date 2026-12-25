//! Which processes listen on this computer, and in which folder each of them works, as the
//! operating system knows it.

use std::{collections::BTreeMap, io, path::PathBuf};

/// A process that takes connections of this computer.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Listener {
    pub process: u32,
    /// The process that started it.
    pub parent: u32,
    /// The name of the program that runs.
    pub program: String,
    /// The folder that it works in.
    pub folder: PathBuf,
    /// The host and the port under which it is asked.
    pub address: String,
}

/// A process as it is read, before its folder is known.
#[derive(Debug, Default, PartialEq)]
struct Process {
    parent: u32,
    program: String,
    /// The addresses that it listens at.
    addresses: Vec<(Host, u16)>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Host {
    V4,
    V6,
}

type Processes = BTreeMap<u32, Process>;

/// The listeners of the processes that this user can see, in the order of their ports. None on
/// a system that is not asked.
pub fn listeners() -> io::Result<Vec<Listener>> {
    let (processes, folders) = system::read()?;
    Ok(listed(&processes, &folders))
}

fn listed(processes: &Processes, folders: &BTreeMap<u32, PathBuf>) -> Vec<Listener> {
    // Pin the exact loopback family. A different process may own the other
    // family or share a socket. Skip addresses with ambiguous ownership.
    let mut owners = BTreeMap::new();
    for (id, process) in processes {
        for (host, port) in &process.addresses {
            let ip = match host {
                Host::V4 => "127.0.0.1",
                Host::V6 => "[::1]",
            };
            let owner = owners.entry((*port, ip)).or_insert(Some(*id));
            if *owner != Some(*id) {
                *owner = None;
            }
        }
    }
    let mut found = Vec::new();
    for ((port, host), id) in owners {
        let Some(id) = id else { continue };
        if let (Some(process), Some(folder)) = (processes.get(&id), folders.get(&id)) {
            found.push(Listener {
                process: id,
                parent: process.parent,
                program: process.program.clone(),
                folder: folder.clone(),
                address: format!("{host}:{port}"),
            });
        }
    }
    found
}

#[cfg(target_os = "macos")]
mod system {
    use super::{Processes, lsof};
    use std::{collections::BTreeMap, io, path::PathBuf, process::Command};

    pub(super) fn read() -> io::Result<(Processes, BTreeMap<u32, PathBuf>)> {
        let processes = lsof::processes(&ask(&["-iTCP", "-sTCP:LISTEN", "-FpRctn"])?);
        if processes.is_empty() {
            return Ok((processes, BTreeMap::new()));
        }
        let ids: Vec<_> = processes.keys().map(u32::to_string).collect();
        let folders = lsof::folders(&ask(&["-a", "-d", "cwd", "-Fpn", "-p", &ids.join(",")])?);
        Ok((processes, folders))
    }

    /// The program ends with a failure as well when it found only a part.
    fn ask(arguments: &[&str]) -> io::Result<String> {
        let output = Command::new("/usr/sbin/lsof")
            .args(["-n", "-P", "-w"])
            .args(arguments)
            .output()?;
        Ok(String::from_utf8_lossy(&output.stdout).into_owned())
    }
}

/// What `lsof -F` prints: one field a line, named by its first letter.
#[cfg(any(target_os = "macos", test))]
mod lsof {
    use super::{Host, Processes};
    use std::{collections::BTreeMap, path::PathBuf};

    pub(super) fn processes(text: &str) -> Processes {
        let mut processes = Processes::new();
        let mut current = None;
        let mut family = None;
        for (field, value) in fields(text) {
            if field == 'p' {
                current = value.parse::<u32>().ok();
            }
            let Some(id) = current else {
                continue;
            };
            let process = processes.entry(id).or_default();
            match field {
                'R' => process.parent = value.parse().unwrap_or_default(),
                'c' => value.clone_into(&mut process.program),
                'f' => family = None,
                't' => {
                    family = match value {
                        "IPv4" => Some(Host::V4),
                        "IPv6" => Some(Host::V6),
                        _ => None,
                    }
                }
                'n' => process.addresses.extend(address(value, family)),
                _ => {}
            }
        }
        processes
    }

    pub(super) fn folders(text: &str) -> BTreeMap<u32, PathBuf> {
        let mut folders = BTreeMap::new();
        let mut current = None;
        for (field, value) in fields(text) {
            if field == 'p' {
                current = value.parse::<u32>().ok();
            } else if field == 'n'
                && let Some(id) = current
            {
                folders.insert(id, PathBuf::from(value));
            }
        }
        folders
    }

    fn fields(text: &str) -> impl Iterator<Item = (char, &str)> {
        text.lines().filter_map(|line| {
            let field = line.chars().next()?;
            Some((field, &line[field.len_utf8()..]))
        })
    }

    /// Nothing for an address of another network than this computer's own.
    fn address(name: &str, family: Option<Host>) -> Option<(Host, u16)> {
        let (host, port) = name.rsplit_once(':')?;
        let host = match host {
            "*" => family?,
            "127.0.0.1" => Host::V4,
            "[::1]" => Host::V6,
            _ => return None,
        };
        Some((host, port.parse().ok()?))
    }
}

#[cfg(target_os = "linux")]
mod system {
    use super::{Process, Processes, table};
    use std::{collections::BTreeMap, fs, io, path::PathBuf};

    pub(super) fn read() -> io::Result<(Processes, BTreeMap<u32, PathBuf>)> {
        let mut sockets = table::listening(&fs::read_to_string("/proc/net/tcp")?);
        // There is none where the second address family is turned off.
        if let Ok(text) = fs::read_to_string("/proc/net/tcp6") {
            sockets.extend(table::listening(&text));
        }
        let (mut processes, mut folders) = (Processes::new(), BTreeMap::new());
        for entry in fs::read_dir("/proc")?.flatten() {
            let Some(id) = entry
                .file_name()
                .to_str()
                .and_then(|name| name.parse().ok())
            else {
                continue;
            };
            // A process of another user, or one that ended meanwhile, shows nothing.
            let Ok(files) = fs::read_dir(entry.path().join("fd")) else {
                continue;
            };
            let mut addresses = Vec::new();
            for target in files
                .flatten()
                .filter_map(|file| fs::read_link(file.path()).ok())
            {
                let inode = target.to_str().and_then(table::socket);
                addresses.extend(inode.and_then(|inode| sockets.get(&inode)).copied());
            }
            let Ok(folder) = fs::read_link(entry.path().join("cwd")) else {
                continue;
            };
            if addresses.is_empty() {
                continue;
            }
            let status = fs::read_to_string(entry.path().join("stat")).unwrap_or_default();
            let (program, parent) = table::program(&status).unwrap_or_default();
            folders.insert(id, folder);
            processes.insert(
                id,
                Process {
                    parent,
                    program,
                    addresses,
                },
            );
        }
        Ok((processes, folders))
    }
}

/// The tables of the `proc` file system (proc(5)).
#[cfg(any(target_os = "linux", test))]
mod table {
    use super::Host;
    use std::collections::BTreeMap;

    const LISTEN: &str = "0A";

    /// The listening sockets by their inode.
    pub(super) fn listening(text: &str) -> BTreeMap<u64, (Host, u16)> {
        let socket = |line: &str| {
            let fields: Vec<_> = line.split_whitespace().collect();
            if fields.get(3) != Some(&LISTEN) {
                return None;
            }
            let (address, port) = fields.get(1)?.split_once(':')?;
            // Each group of four bytes is printed as a number of the computer's own byte order.
            let host = match address {
                "00000000" => Host::V4,
                "00000000000000000000000000000000" => Host::V6,
                "0100007F" | "7F000001" => Host::V4,
                "00000000000000000000000001000000" | "00000000000000000000000000000001" => Host::V6,
                _ => return None,
            };
            let port = u16::from_str_radix(port, 16).ok()?;
            Some((fields.get(9)?.parse().ok()?, (host, port)))
        };
        text.lines().filter_map(socket).collect()
    }

    pub(super) fn socket(target: &str) -> Option<u64> {
        let inode = target.strip_prefix("socket:[")?.strip_suffix(']')?;
        inode.parse().ok()
    }

    /// The name and the parent in `/proc/<pid>/stat`. The name can hold spaces and brackets.
    pub(super) fn program(stat: &str) -> Option<(String, u32)> {
        let (_, rest) = stat.split_once('(')?;
        let (name, rest) = rest.rsplit_once(')')?;
        let parent = rest.split_whitespace().nth(1)?.parse().ok()?;
        Some((name.to_owned(), parent))
    }
}

#[cfg(not(any(target_os = "macos", target_os = "linux")))]
mod system {
    use super::Processes;
    use std::{collections::BTreeMap, io, path::PathBuf};

    pub(super) fn read() -> io::Result<(Processes, BTreeMap<u32, PathBuf>)> {
        Ok((Processes::new(), BTreeMap::new()))
    }
}

#[cfg(test)]
mod tests {
    use super::{Host, Listener, listed, listeners, lsof, table};
    use std::{
        net::{Ipv4Addr, TcpListener},
        path::PathBuf,
    };

    #[test]
    fn a_listener_of_this_process_is_found_in_its_folder() {
        let socket = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).expect("bind");
        let port = socket.local_addr().expect("address").port();
        let found = listeners().expect("listeners");
        let own: Vec<_> = found
            .iter()
            .filter(|listener| {
                listener.process == std::process::id()
                    && listener.address.ends_with(&format!(":{port}"))
            })
            .collect();
        let [own] = own.as_slice() else {
            panic!("{found:?}");
        };
        let folder = std::env::current_dir().and_then(|folder| folder.canonicalize());
        assert_eq!(own.folder.canonicalize().ok(), folder.ok());
        assert!(!own.program.is_empty() && own.parent != 0);
    }

    #[test]
    fn two_servers_that_share_a_port_keep_their_own_addresses() {
        let processes = lsof::processes(
            "p7\nR1\ncnode\nf12\nn127.0.0.1:3000\nf13\nn172.30.1.67:3000\n\
             p8\nR7\ncbun\nf4\nn[::1]:3000\nf5\ntIPv4\nn*:4000\nf6\ntIPv4\nn*:4000\n",
        );
        let folders = lsof::folders("p7\nfcwd\nn/work/one app\np8\nfcwd\nn/work/two\n");
        let listener = |process, parent, program: &str, folder: &str, address: &str| Listener {
            process,
            parent,
            program: program.to_owned(),
            folder: PathBuf::from(folder),
            address: address.to_owned(),
        };
        assert_eq!(
            listed(&processes, &folders),
            [
                listener(7, 1, "node", "/work/one app", "127.0.0.1:3000"),
                listener(8, 7, "bun", "/work/two", "[::1]:3000"),
                listener(8, 7, "bun", "/work/two", "127.0.0.1:4000"),
            ]
        );
    }

    #[test]
    fn an_ambiguous_owner_or_address_family_does_not_authorize_a_request() {
        let processes =
            lsof::processes("p7\nf12\nn127.0.0.1:3000\nf13\nn*:4000\np8\nf14\nn127.0.0.1:3000\n");
        // The second process has no visible working directory.
        let folders = lsof::folders("p7\nfcwd\nn/work/one\n");
        assert!(listed(&processes, &folders).is_empty());
    }

    #[test]
    fn the_proc_tables_name_the_listening_sockets_only() {
        let text = "  sl  local_address rem_address   st tx_queue rx_queue tr tm->when retrnsmt   uid  timeout inode\n\
            0: 0100007F:1435 00000000:0000 0A 00000000:00000000 00:00000000 00000000  1000        0 901 1 0\n\
            1: 0100007F:1435 0100007F:D2F0 01 00000000:00000000 00:00000000 00000000  1000        0 902 1 0\n\
            2: 4301A8C0:0050 00000000:0000 0A 00000000:00000000 00:00000000 00000000  1000        0 903 1 0\n\
            3: 00000000000000000000000001000000:0BB8 00000000000000000000000000000000:0000 0A 00000000:00000000 00:00000000 00000000  1000        0 904 1 0\n";
        let sockets = table::listening(text);
        assert_eq!(
            sockets.into_iter().collect::<Vec<_>>(),
            [(901, (Host::V4, 5173)), (904, (Host::V6, 3000))]
        );
        assert_eq!(table::socket("socket:[901]"), Some(901));
        assert_eq!(table::socket("/dev/null"), None);
        assert_eq!(
            table::program("42 (next (v16)) S 7 42 42 0 -1"),
            Some(("next (v16)".to_owned(), 7))
        );
    }
}
