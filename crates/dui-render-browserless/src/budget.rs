//! Work budgets for confined child processes.
//!
//! A child's limit is its **CPU time** (user + system, every thread, its live descendants and
//! the children it has reaped), not the wall clock. The same work costs about the same CPU
//! time on an idle or a loaded machine, while its wall-clock time grows with every other
//! process competing for the cores: a worker that needs 2 s of CPU took 1 s of wall clock on
//! an idle 8-core VM and 8 s under 32 busy processes (#948). A wall-clock limit therefore
//! turned machine load into a different result. The CPU budget does not.
//!
//! A wall-clock backstop, a fixed multiple of the CPU budget, still ends a child that stops
//! making progress without using CPU (blocked on a read or a never-settling wait). Hitting
//! it, or any other limit, is reported as a [`LimitHit`] whose reason names the limit, so a
//! caller labels the result as a resource-limit failure instead of a different model.

use std::{
    fmt,
    process::Child,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::{Duration, Instant},
};

#[cfg(target_os = "macos")]
use std::{mem::MaybeUninit, sync::OnceLock};

/// Wall-clock backstop as a multiple of the CPU budget.
pub const WALL_BACKSTOP_FACTOR: u32 = 6;
/// How often process usage is sampled. Exit is still polled every [`EXIT_POLL`]. Linux reads
/// `/proc` directly and macOS uses `proc_pid_rusage`; the remaining platforms spawn `ps`, so
/// they sample less often to keep the sampler's own cost small next to the work it bounds.
#[cfg(target_os = "linux")]
const SAMPLE_EVERY: Duration = Duration::from_millis(25);
#[cfg(not(target_os = "linux"))]
const SAMPLE_EVERY: Duration = Duration::from_millis(100);
const EXIT_POLL: Duration = Duration::from_millis(5);

/// Limits for one child process.
#[derive(Clone, Copy, Debug)]
pub struct ProcessBudget {
    /// CPU time of the child and its descendants.
    pub cpu: Duration,
    /// Wall-clock backstop for a child that makes no progress.
    pub wall_backstop: Duration,
    /// Resident set size of the child process itself.
    pub memory_cap_bytes: Option<u64>,
}

impl ProcessBudget {
    /// A CPU budget with the standard wall-clock backstop.
    pub fn cpu(cpu: Duration) -> Self {
        let cpu = cpu.max(Duration::from_millis(1));
        Self {
            cpu,
            wall_backstop: cpu.saturating_mul(WALL_BACKSTOP_FACTOR),
            memory_cap_bytes: None,
        }
    }

    /// `limit` in place of the standard backstop, when there is one.
    pub fn with_wall_backstop(mut self, limit: Option<Duration>) -> Self {
        self.wall_backstop = limit.unwrap_or(self.wall_backstop);
        self
    }

    pub fn with_memory_cap(mut self, bytes: u64) -> Self {
        self.memory_cap_bytes = Some(bytes);
        self
    }
}

/// Which limit ended a child.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LimitHit {
    CpuTime {
        used: Duration,
        budget: Duration,
    },
    WallClock {
        limit: Duration,
        cpu: Option<Duration>,
    },
    Memory {
        rss: u64,
        cap: u64,
    },
    Cancelled,
}

impl LimitHit {
    /// Stable machine-readable name of the limit, used as the `resourceLimit` label.
    pub fn kind(&self) -> &'static str {
        match self {
            Self::CpuTime { .. } => "cpu-time",
            Self::WallClock { .. } => "wall-clock",
            Self::Memory { .. } => "memory",
            Self::Cancelled => "cancelled",
        }
    }
}

impl fmt::Display for LimitHit {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::CpuTime { used, budget } => write!(
                f,
                "timeout-exceeded: cpu time {} ms exceeds the {} ms work budget",
                used.as_millis(),
                budget.as_millis()
            ),
            Self::WallClock { limit, cpu } => write!(
                f,
                "timeout-exceeded: wall-clock backstop {} ms reached with {} cpu time (process not progressing)",
                limit.as_millis(),
                cpu.map_or_else(
                    || "unknown".to_owned(),
                    |cpu| format!("{} ms", cpu.as_millis())
                )
            ),
            Self::Memory { rss, cap } => write!(
                f,
                "memory-cap-exceeded: rss {rss} bytes exceeds {cap} bytes"
            ),
            Self::Cancelled => f.write_str("execution-cancelled: stale hot-reload generation"),
        }
    }
}

/// The work budget in milliseconds when `reason` says that a run used all of it. A slow computer
/// and a script that never ends both do that.
pub fn used_up_budget_of(reason: &str) -> Option<u64> {
    let used = reason.strip_prefix("timeout-exceeded: cpu time ")?;
    let (_, budget) = used.split_once(" ms exceeds the ")?;
    let (budget, _) = budget.split_once(" ms work budget")?;
    budget.parse().ok()
}

/// Resource-limit label for a machine-readable failure reason produced by this module or by
/// the browserless adapter, or `None` when the reason is not a resource limit. Reasons start
/// with their code (`timeout-exceeded: …`).
pub fn resource_limit_of(reason: &str) -> Option<&'static str> {
    let code = reason
        .split(|c: char| c == ':' || c.is_whitespace())
        .next()
        .unwrap_or_default();
    match code {
        "timeout-exceeded" => Some(if reason.contains("wall-clock backstop") {
            "wall-clock"
        } else {
            "cpu-time"
        }),
        "memory-cap-exceeded" => Some("memory"),
        "output-size-cap-exceeded" => Some("output-size"),
        _ => None,
    }
}

/// Usage of a process tree at one sample.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Usage {
    pub cpu: Duration,
    pub rss: Option<u64>,
}

/// Wait for `child` while it stays inside `budget`. On a hit the child is killed and the hit
/// is returned with the usage last sampled. On exit, the final usage is returned.
pub fn wait_within(
    child: &mut Child,
    budget: ProcessBudget,
    cancellation: Option<&Arc<AtomicBool>>,
) -> std::io::Result<Result<Usage, LimitHit>> {
    watch(child, budget, cancellation, &mut |_| {}, Image::Running)
}

/// Only an external worker changes executable at startup. The generic
/// wait above may deliberately run the caller's own executable.
pub(crate) fn wait_for_worker(
    child: &mut Child,
    budget: ProcessBudget,
    cancellation: Option<&Arc<AtomicBool>>,
    observe: &mut dyn FnMut(Usage),
) -> std::io::Result<Result<Usage, LimitHit>> {
    watch(child, budget, cancellation, observe, Image::Launching)
}

enum Image {
    Launching,
    Running,
}

impl Image {
    fn sample(&mut self, pid: u32) -> Option<Usage> {
        // Read the executable *before* the sample. The child can complete
        // exec between two reads. Once observed, its image never goes back.
        #[cfg(target_os = "linux")]
        if matches!(self, Self::Launching) && still_in_launcher(pid) {
            return tree_usage(pid).map(|usage| Usage { rss: None, ..usage });
        }
        *self = Self::Running;
        tree_usage(pid)
    }
}

#[cfg(target_os = "linux")]
fn still_in_launcher(pid: u32) -> bool {
    use std::os::unix::fs::MetadataExt;
    let own = std::fs::metadata("/proc/self/exe");
    let child = std::fs::metadata(format!("/proc/{pid}/exe"));
    // A missing identity never exempts a sample from the memory limit.
    matches!((own, child), (Ok(a), Ok(b)) if a.dev() == b.dev() && a.ino() == b.ino())
}

fn watch(
    child: &mut Child,
    budget: ProcessBudget,
    cancellation: Option<&Arc<AtomicBool>>,
    observe: &mut dyn FnMut(Usage),
    mut image: Image,
) -> std::io::Result<Result<Usage, LimitHit>> {
    let started = Instant::now();
    let pid = child.id();
    let mut usage = Usage::default();
    let mut sampled_at: Option<Instant> = None;
    loop {
        // On Linux and macOS an exited child stays readable as a zombie until it is reaped.
        // Detect that state without calling `try_wait`: the final sample is the only exact
        // sample, and reaping the child first destroys it. Other platforms keep the older
        // best-effort behaviour: the last periodic sample can miss the child's final slice.
        match exited_before_reap(pid) {
            Some(true) => {
                if let Some(sample) = tree_usage(pid) {
                    merge_sample(&mut usage, sample);
                }
                if child.try_wait()?.is_some() {
                    return Ok(Ok(usage));
                }
            }
            Some(false) => {}
            None => {
                if child.try_wait()?.is_some() {
                    return Ok(Ok(usage));
                }
            }
        }
        let hit = if cancellation.is_some_and(|flag| flag.load(Ordering::Relaxed)) {
            Some(LimitHit::Cancelled)
        } else {
            if sampled_at.is_none_or(|at| at.elapsed() >= SAMPLE_EVERY) {
                if let Some(sample) = image.sample(pid) {
                    merge_sample(&mut usage, sample);
                    observe(usage);
                }
                // Sample again on the very next exit poll while the child
                // still shares the launcher's address space. CPU, cancellation
                // and wall-clock accounting start with the first poll.
                sampled_at = matches!(image, Image::Running).then(Instant::now);
            }
            exceeded(&usage, budget, started.elapsed())
        };
        if let Some(hit) = hit {
            let _ = child.kill();
            let _ = child.wait();
            return Ok(Err(hit));
        }
        thread::sleep(EXIT_POLL);
    }
}

/// CPU usage is cumulative work already done, so it never moves backwards. Keeping the
/// maximum also protects the total from process-table implementations that report a zombie
/// with zero CPU after its task has exited. RSS is a current value, not a cumulative one.
fn merge_sample(usage: &mut Usage, sample: Usage) {
    usage.cpu = usage.cpu.max(sample.cpu);
    if sample.rss.is_some() {
        usage.rss = sample.rss;
    }
}

/// The first limit `usage` exceeds after `elapsed` wall-clock time, if any.
pub fn exceeded(usage: &Usage, budget: ProcessBudget, elapsed: Duration) -> Option<LimitHit> {
    if usage.cpu > budget.cpu {
        return Some(LimitHit::CpuTime {
            used: usage.cpu,
            budget: budget.cpu,
        });
    }
    if let (Some(rss), Some(cap)) = (usage.rss, budget.memory_cap_bytes)
        && rss > cap
    {
        return Some(LimitHit::Memory { rss, cap });
    }
    if elapsed > budget.wall_backstop {
        return Some(LimitHit::WallClock {
            limit: budget.wall_backstop,
            cpu: (usage.cpu > Duration::ZERO).then_some(usage.cpu),
        });
    }
    None
}

/// One process in a process table.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ProcessRow {
    pub pid: u32,
    pub ppid: u32,
    /// CPU time of the process, including the children it has reaped.
    pub cpu: Duration,
    pub rss: Option<u64>,
}

/// CPU time of `root` and every live descendant; RSS of `root` itself.
pub fn sum_tree(rows: &[ProcessRow], root: u32) -> Option<Usage> {
    let root_row = rows.iter().find(|row| row.pid == root)?;
    let mut members = vec![root];
    let mut cursor = 0;
    while cursor < members.len() {
        let parent = members[cursor];
        for row in rows {
            if row.ppid == parent && row.pid != parent && !members.contains(&row.pid) {
                members.push(row.pid);
            }
        }
        cursor += 1;
    }
    let cpu = rows
        .iter()
        .filter(|row| members.contains(&row.pid))
        .map(|row| row.cpu)
        .sum();
    Some(Usage {
        cpu,
        rss: root_row.rss,
    })
}

/// Usage of the process tree rooted at `pid` (CPU of the tree, RSS of `pid`), or `None` when
/// it cannot be read.
#[cfg(target_os = "linux")]
pub fn tree_usage(pid: u32) -> Option<Usage> {
    let mut usage = sum_tree(&process_table_for(pid)?, pid)?;
    usage.rss = root_rss(pid);
    Some(usage)
}

/// Usage of the process tree rooted at `pid` (CPU of the tree, RSS of `pid`), or `None` when
/// it cannot be read.
#[cfg(target_os = "macos")]
pub fn tree_usage(pid: u32) -> Option<Usage> {
    macos_tree_usage(pid)
}

/// Usage of the process tree rooted at `pid` (CPU of the tree, RSS of `pid`), or `None` when
/// it cannot be read.
#[cfg(not(any(target_os = "linux", target_os = "macos")))]
pub fn tree_usage(pid: u32) -> Option<Usage> {
    sum_tree(&process_table()?, pid)
}

/// Whether `pid` has exited but still exists as its parent's unreaped zombie. `None` means
/// this platform or process does not expose that state.
#[cfg(target_os = "linux")]
fn exited_before_reap(pid: u32) -> Option<bool> {
    let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    let close = stat.rfind(')')?;
    let state = stat[close + 1..].split_whitespace().next()?;
    Some(matches!(state, "Z" | "X" | "x"))
}

/// Whether `pid` has exited but still exists as its parent's unreaped zombie. `None` means
/// this platform or process does not expose that state.
#[cfg(target_os = "macos")]
fn exited_before_reap(pid: u32) -> Option<bool> {
    let info = macos_rusage(pid)?;
    Some(info.ri_proc_exit_abstime != 0)
}

/// Whether `pid` has exited but still exists as its parent's unreaped zombie. `None` means
/// this platform or process does not expose that state.
#[cfg(not(any(target_os = "linux", target_os = "macos")))]
fn exited_before_reap(_pid: u32) -> Option<bool> {
    None
}

/// Parse one `/proc/<pid>/stat` line: pid, ppid and utime + stime + cutime + cstime. The
/// times are USER_HZ ticks, which the Linux ABI fixes at 100 per second.
pub fn parse_proc_stat(line: &str) -> Option<(u32, u32, Duration)> {
    let open = line.find('(')?;
    let close = line.rfind(')')?;
    let pid = line[..open].trim().parse().ok()?;
    let fields: Vec<&str> = line[close + 1..].split_whitespace().collect();
    // Field 3 (state) is index 0, so field N is index N - 3.
    let ppid = fields.get(1)?.parse().ok()?;
    let ticks: u64 = [11, 12, 13, 14]
        .iter()
        .map(|index| {
            fields
                .get(*index)
                .and_then(|value| value.parse::<i64>().ok())
                .map_or(0, |value| value.max(0) as u64)
        })
        .sum();
    Some((pid, ppid, Duration::from_millis(ticks.saturating_mul(10))))
}

/// The live tree under `root`, read through each thread's `children` list, falling back to a
/// scan of every `/proc/<pid>/stat` when the kernel does not provide that list.
#[cfg(target_os = "linux")]
fn process_table_for(root: u32) -> Option<Vec<ProcessRow>> {
    let read = |pid: u32| -> Option<ProcessRow> {
        let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
        let (pid, ppid, cpu) = parse_proc_stat(&stat)?;
        Some(ProcessRow {
            pid,
            ppid,
            cpu,
            rss: None,
        })
    };
    let mut rows = vec![read(root)?];
    let mut cursor = 0;
    while cursor < rows.len() {
        let pid = rows[cursor].pid;
        cursor += 1;
        let Ok(tasks) = std::fs::read_dir(format!("/proc/{pid}/task")) else {
            continue;
        };
        for task in tasks.flatten() {
            let Ok(children) = std::fs::read_to_string(task.path().join("children")) else {
                return process_table_scan();
            };
            for child in children.split_whitespace() {
                if let Some(row) = child.parse().ok().and_then(read)
                    && !rows.iter().any(|known| known.pid == row.pid)
                {
                    rows.push(row);
                }
            }
        }
    }
    Some(rows)
}

#[cfg(target_os = "linux")]
fn process_table_scan() -> Option<Vec<ProcessRow>> {
    let mut rows = Vec::new();
    for entry in std::fs::read_dir("/proc").ok()?.flatten() {
        let name = entry.file_name();
        let Some(pid) = name.to_str().and_then(|name| name.parse::<u32>().ok()) else {
            continue;
        };
        let Ok(stat) = std::fs::read_to_string(format!("/proc/{pid}/stat")) else {
            continue;
        };
        let Some((pid, ppid, cpu)) = parse_proc_stat(&stat) else {
            continue;
        };
        rows.push(ProcessRow {
            pid,
            ppid,
            cpu,
            rss: None,
        });
    }
    Some(rows)
}

#[cfg(target_os = "linux")]
fn root_rss(pid: u32) -> Option<u64> {
    let status = std::fs::read_to_string(format!("/proc/{pid}/status")).ok()?;
    let line = status.lines().find(|line| line.starts_with("VmRSS:"))?;
    let kb = line.split_whitespace().nth(1)?.parse::<u64>().ok()?;
    Some(kb.saturating_mul(1024))
}

/// macOS process-tree usage. `proc_pid_rusage` is exact for a live process and for a zombie,
/// and its child counters include the descendants that child has reaped. Adding that value for
/// every live or zombie member therefore counts finished descendants exactly once: a zombie is
/// still in the tree itself; after it is reaped it is gone and its time is in its parent's
/// child counters. Descendants that outlive the root are reparented before the root becomes a
/// zombie, so no platform interface can attribute their final slice back to the root; periodic
/// samples keep the cumulative total already observed instead of lowering it.
#[cfg(target_os = "macos")]
fn macos_tree_usage(root: u32) -> Option<Usage> {
    let mut members = vec![root];
    let mut cursor = 0;
    while cursor < members.len() {
        let parent = members[cursor];
        cursor += 1;
        let Some(children) = macos_child_pids(parent) else {
            continue;
        };
        for child in children {
            if child != parent && !members.contains(&child) {
                members.push(child);
            }
        }
    }

    let mut cpu = Duration::ZERO;
    let mut rss = None;
    for member in members {
        let Some(info) = macos_rusage(member) else {
            if member == root {
                return None;
            }
            continue;
        };
        cpu = cpu.saturating_add(macos_cpu(&info)?);
        if member == root {
            rss = Some(info.ri_resident_size);
        }
    }
    Some(Usage { cpu, rss })
}

#[cfg(target_os = "macos")]
fn macos_cpu(info: &libc::rusage_info_v4) -> Option<Duration> {
    let ticks = u128::from(info.ri_user_time)
        + u128::from(info.ri_system_time)
        + u128::from(info.ri_child_user_time)
        + u128::from(info.ri_child_system_time);
    mach_duration(ticks)
}

/// Convert Mach absolute-time units to nanoseconds with the machine's timebase.
#[cfg(target_os = "macos")]
fn mach_duration(ticks: u128) -> Option<Duration> {
    let (numer, denom) = mach_timebase()?;
    let nanos = ticks.saturating_mul(u128::from(numer)) / u128::from(denom);
    Some(Duration::from_nanos(nanos.min(u128::from(u64::MAX)) as u64))
}

#[cfg(target_os = "macos")]
#[allow(deprecated)]
fn mach_timebase() -> Option<(u32, u32)> {
    static TIMEBASE: OnceLock<Option<(u32, u32)>> = OnceLock::new();
    *TIMEBASE.get_or_init(|| {
        let mut info = MaybeUninit::<libc::mach_timebase_info>::uninit();
        // SAFETY: `info` is valid writable memory for the output structure.
        let status = unsafe { libc::mach_timebase_info(info.as_mut_ptr()) };
        if status != 0 {
            None
        } else {
            // SAFETY: a successful call initializes the whole output structure.
            let info = unsafe { info.assume_init() };
            (info.denom != 0).then_some((info.numer, info.denom))
        }
    })
}

#[cfg(target_os = "macos")]
fn macos_rusage(pid: u32) -> Option<libc::rusage_info_v4> {
    let mut info = MaybeUninit::<libc::rusage_info_v4>::uninit();
    // SAFETY: `info` is valid writable memory for a version-4 rusage structure. The libc type
    // alias models the C API's opaque pointer type, so the struct pointer is cast accordingly.
    let status = unsafe {
        libc::proc_pid_rusage(
            pid as i32,
            libc::RUSAGE_INFO_V4,
            info.as_mut_ptr() as *mut libc::rusage_info_t,
        )
    };
    if status != 0 {
        return None;
    }
    // SAFETY: a successful `proc_pid_rusage` call initializes the whole requested structure.
    Some(unsafe { info.assume_init() })
}

#[cfg(target_os = "macos")]
fn macos_child_pids(parent: u32) -> Option<Vec<u32>> {
    let mut capacity = 16usize;
    loop {
        let mut buffer = vec![0i32; capacity];
        let bytes = capacity.checked_mul(std::mem::size_of::<i32>())?;
        let bytes = i32::try_from(bytes).ok()?;
        // SAFETY: `buffer` is valid writable memory for `bytes` bytes.
        let count =
            unsafe { libc::proc_listchildpids(parent as i32, buffer.as_mut_ptr().cast(), bytes) };
        if count < 0 {
            return None;
        }
        let count = count as usize;
        if count < capacity {
            buffer.truncate(count);
            return Some(
                buffer
                    .into_iter()
                    .filter_map(|pid| u32::try_from(pid).ok())
                    .filter(|pid| *pid != 0)
                    .collect(),
            );
        }
        capacity = capacity.checked_mul(2)?;
        if capacity > 1_048_576 {
            return None;
        }
    }
}

/// Parse a `ps` `time` column: `[[dd-]hh:]mm:ss[.cc]`.
pub fn parse_ps_time(text: &str) -> Option<Duration> {
    let (days, rest) = match text.split_once('-') {
        Some((days, rest)) => (days.parse::<u64>().ok()?, rest),
        None => (0, text),
    };
    let mut seconds = 0.0_f64;
    for part in rest.split(':') {
        seconds = seconds * 60.0 + part.parse::<f64>().ok()?;
    }
    Some(Duration::from_secs(days * 86_400) + Duration::from_secs_f64(seconds.max(0.0)))
}

#[cfg(not(any(target_os = "linux", target_os = "macos")))]
fn process_table() -> Option<Vec<ProcessRow>> {
    let output = std::process::Command::new("ps")
        .args(["-A", "-o", "pid=,ppid=,time=,rss="])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&output.stdout);
    Some(
        text.lines()
            .filter_map(|line| {
                let mut fields = line.split_whitespace();
                Some(ProcessRow {
                    pid: fields.next()?.parse().ok()?,
                    ppid: fields.next()?.parse().ok()?,
                    cpu: parse_ps_time(fields.next()?)?,
                    rss: fields
                        .next()
                        .and_then(|kb| kb.parse::<u64>().ok())
                        .map(|kb| kb.saturating_mul(1024)),
                })
            })
            .collect(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(target_os = "linux")]
    #[test]
    fn only_the_launchers_inherited_rss_is_excluded() {
        let mut image = Image::Launching;
        let own = std::process::id();
        let inherited = image.sample(own).expect("the launcher");
        assert_eq!(inherited.rss, None);
        assert!(matches!(image, Image::Launching));
        let mut program = shell("exec sleep 2");
        let started = Instant::now();
        while still_in_launcher(program.id()) {
            assert!(started.elapsed() < Duration::from_secs(1));
            thread::yield_now();
        }
        let _ = image.sample(program.id());
        let _ = program.kill();
        program.wait().expect("reap");
        assert!(matches!(image, Image::Running));
        // No later sample, even of the same executable, skips RSS.
        assert!(image.sample(own).expect("running").rss.is_some());
        assert!(!still_in_launcher(u32::MAX));
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn the_first_worker_image_is_subject_to_the_rss_backstop() {
        let mut child = shell("exec sleep 2");
        let budget = ProcessBudget::cpu(Duration::from_secs(1)).with_memory_cap(1);
        let hit = wait_for_worker(&mut child, budget, None, &mut |_| {})
            .expect("wait")
            .expect_err("the worker is larger than a byte");
        assert!(matches!(hit, LimitHit::Memory { rss, cap: 1 } if rss > 1));
    }

    #[test]
    fn proc_stat_sums_own_and_reaped_child_ticks() {
        let line = "4242 (node worker (x)) S 4200 4242 4200 0 -1 4194560 100 0 0 0 250 30 7 3 20 0 11 0 1 2 3";
        let (pid, ppid, cpu) = parse_proc_stat(line).expect("parsed");
        assert_eq!((pid, ppid), (4242, 4200));
        assert_eq!(cpu, Duration::from_millis((250 + 30 + 7 + 3) * 10));
    }

    #[test]
    fn ps_time_formats() {
        assert_eq!(parse_ps_time("0:01.25"), Some(Duration::from_millis(1250)));
        assert_eq!(parse_ps_time("01:02:03"), Some(Duration::from_secs(3723)));
        assert_eq!(
            parse_ps_time("1-00:00:01"),
            Some(Duration::from_secs(86_401))
        );
        assert_eq!(parse_ps_time("x"), None);
    }

    #[test]
    fn tree_sums_descendants_only() {
        let row = |pid, ppid, ms| ProcessRow {
            pid,
            ppid,
            cpu: Duration::from_millis(ms),
            rss: Some(u64::from(pid)),
        };
        let rows = [
            row(1, 0, 5),
            row(10, 1, 100),
            row(11, 10, 40),
            row(12, 11, 2),
            row(20, 1, 900),
        ];
        let usage = sum_tree(&rows, 10).expect("root present");
        assert_eq!(usage.cpu, Duration::from_millis(142));
        assert_eq!(usage.rss, Some(10));
        assert_eq!(sum_tree(&rows, 99), None);
    }

    #[test]
    fn cpu_budget_is_checked_before_the_wall_backstop() {
        let budget = ProcessBudget::cpu(Duration::from_millis(100)).with_memory_cap(1000);
        assert_eq!(budget.wall_backstop, Duration::from_millis(600));
        let busy = Usage {
            cpu: Duration::from_millis(150),
            rss: Some(10),
        };
        assert_eq!(
            exceeded(&busy, budget, Duration::from_secs(5)),
            Some(LimitHit::CpuTime {
                used: Duration::from_millis(150),
                budget: Duration::from_millis(100)
            })
        );
        // A starved child: far past the old wall-clock limit, little CPU, still inside its budget.
        let starved = Usage {
            cpu: Duration::from_millis(60),
            rss: Some(10),
        };
        assert_eq!(exceeded(&starved, budget, Duration::from_millis(550)), None);
        let blocked = exceeded(&starved, budget, Duration::from_millis(601)).expect("backstop");
        assert_eq!(blocked.kind(), "wall-clock");
        let big = Usage {
            cpu: Duration::ZERO,
            rss: Some(2000),
        };
        assert_eq!(
            exceeded(&big, budget, Duration::ZERO).map(|hit| hit.kind()),
            Some("memory")
        );
    }

    fn shell(script: &str) -> Child {
        std::process::Command::new("sh")
            .args(["-c", script])
            .spawn()
            .expect("spawn sh")
    }

    #[test]
    fn sampling_reads_this_process() {
        let usage = tree_usage(std::process::id()).expect("own process is readable");
        assert!(usage.rss.is_some_and(|rss| rss > 0), "{usage:?}");
    }

    #[test]
    fn a_child_spinning_past_its_cpu_budget_is_ended_with_a_cpu_time_hit() {
        let mut child = shell("while :; do :; done");
        // On a loaded machine the child may wait minutes for 300 ms of CPU. The order of the
        // two limits is the subject of `cpu_budget_is_checked_before_the_wall_backstop`.
        let budget = ProcessBudget::cpu(Duration::from_millis(300))
            .with_wall_backstop(Some(Duration::from_secs(600)));
        let hit = wait_within(&mut child, budget, None)
            .expect("wait")
            .expect_err("budget hit");
        assert_eq!(hit.kind(), "cpu-time", "{hit}");
        assert!(
            child.try_wait().expect("status").is_some(),
            "child was killed"
        );
    }

    #[test]
    fn a_child_that_uses_no_cpu_is_ended_only_by_the_wall_clock_backstop() {
        let mut child = shell("sleep 30");
        let budget = ProcessBudget::cpu(Duration::from_millis(200));
        let started = Instant::now();
        let hit = wait_within(&mut child, budget, None)
            .expect("wait")
            .expect_err("backstop hit");
        assert_eq!(hit.kind(), "wall-clock", "{hit}");
        // Not at the 200 ms budget: a blocked child is ended at the 1200 ms backstop.
        assert!(started.elapsed() >= Duration::from_millis(1200));
    }

    #[test]
    fn a_child_that_finishes_inside_its_budget_reports_its_usage() {
        // Several Linux clock ticks of shell work (about 110 ms on the CI VM). Linux cannot
        // report a shorter exact total: `/proc` CPU counters are tick integers. macOS exposes
        // nanosecond-scale accounting. Either way the final zombie sample must not be lost.
        let mut child = shell("i=0; while [ $i -lt 200000 ]; do i=$((i+1)); done; sleep 0.2");
        let usage = wait_within(
            &mut child,
            ProcessBudget::cpu(Duration::from_secs(30)),
            None,
        )
        .expect("wait")
        .expect("finished");
        assert!(usage.cpu > Duration::ZERO, "{usage:?}");
        assert!(
            child
                .try_wait()
                .expect("status")
                .is_some_and(|s| s.success())
        );
    }

    #[test]
    fn cpu_usage_does_not_move_backwards_between_samples() {
        let mut usage = Usage {
            cpu: Duration::from_millis(90),
            rss: Some(1024),
        };
        merge_sample(
            &mut usage,
            Usage {
                cpu: Duration::ZERO,
                rss: None,
            },
        );
        assert_eq!(usage.cpu, Duration::from_millis(90));
        assert_eq!(usage.rss, Some(1024));
    }

    #[test]
    fn a_finished_tree_includes_a_reaped_child() {
        let mut child =
            shell("sh -c 'i=0; while [ $i -lt 100000 ]; do i=$((i+1)); done'; sleep 0.2");
        let usage = wait_within(
            &mut child,
            ProcessBudget::cpu(Duration::from_secs(30)),
            None,
        )
        .expect("wait")
        .expect("finished");
        assert!(usage.cpu > Duration::ZERO, "{usage:?}");
    }

    #[test]
    fn reasons_round_trip_to_resource_limit_labels() {
        let cpu = LimitHit::CpuTime {
            used: Duration::from_millis(12),
            budget: Duration::from_millis(10),
        };
        let wall = LimitHit::WallClock {
            limit: Duration::from_millis(60),
            cpu: None,
        };
        let memory = LimitHit::Memory { rss: 2, cap: 1 };
        for hit in [cpu, wall, memory] {
            assert_eq!(resource_limit_of(&hit.to_string()), Some(hit.kind()));
            let budget = match &hit {
                LimitHit::CpuTime { budget, .. } => u64::try_from(budget.as_millis()).ok(),
                LimitHit::WallClock { .. } | LimitHit::Memory { .. } | LimitHit::Cancelled => None,
            };
            assert_eq!(used_up_budget_of(&hit.to_string()), budget);
        }
        assert_eq!(
            resource_limit_of("output-size-cap-exceeded: 9 bytes exceeds 1 bytes"),
            Some("output-size")
        );
        assert_eq!(
            resource_limit_of("execution-input-missing: no HTML shell"),
            None
        );
        assert_eq!(resource_limit_of(&LimitHit::Cancelled.to_string()), None);
    }
}
