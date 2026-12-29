//! A project build hook may finish before its helpers close inherited pipes.
use super::*;
use std::time::Instant;

#[test]
fn an_exited_build_never_waits_for_an_idle_descendant_to_close_its_pipes() {
    let mut command = Command::new("sh");
    command.args(["-c", "printf first; printf second >&2; sleep 5 & exit 0"]);
    let started = Instant::now();
    let result = run_bounded(&mut command, Duration::from_millis(250), "probe");
    assert!(started.elapsed() < Duration::from_secs(3), "{result:?}");
    let output = result.expect("finished child with both streams drained");
    assert!(output.status.success());
    assert_eq!(output.stdout, b"first");
    assert_eq!(output.stderr, b"second");
}

#[test]
fn the_backstop_covers_an_open_pipe_and_drains_discarded_bytes() {
    use std::{
        io::{ErrorKind, Write},
        os::unix::net::UnixStream,
    };
    let (local, _held) = UnixStream::pair().expect("test pair");
    let deadline = pipe::Deadline::new(Duration::from_millis(60));
    let error = pipe::drain(deadline, local, 3).expect_err("no input");
    assert_eq!(error.kind(), ErrorKind::TimedOut);

    for (data, truncated) in [(b"abc".as_slice(), false), (b"abcde", true)] {
        let (local, mut output) = UnixStream::pair().expect("test pair");
        output.write_all(data).expect("test stream");
        drop(output);
        let deadline = pipe::Deadline::new(Duration::from_secs(1));
        assert_eq!(
            pipe::drain(deadline, local, 3).expect("drain"),
            (b"abc".to_vec(), truncated)
        );
    }
}

#[test]
fn a_stalled_build_reports_the_original_wall_clock_limit() {
    let mut command = Command::new("sleep");
    command.arg("5");
    let error =
        run_bounded(&mut command, Duration::from_millis(50), "probe").expect_err("wall backstop");
    assert_eq!(budget::resource_limit_of(&error), Some("wall-clock"));
    assert!(error.ends_with("(probe)"));
}

#[test]
fn verbose_diagnostics_preserve_the_first_message_and_terminal_failure() {
    let mut command = Command::new("sh");
    command.args([
        "-c",
        "printf 'first warning\\n' >&2; dd if=/dev/zero bs=65536 count=33 1>&2 2>/dev/null; printf 'final plugin failure\\n' >&2; exit 7",
    ]);
    let output = run_bounded(&mut command, Duration::from_secs(5), "verbose probe")
        .expect("the helper terminated");
    assert_eq!(output.status.code(), Some(7));
    assert!(output.stderr.starts_with(b"first warning\n"));
    assert!(output.stderr.ends_with(b"final plugin failure\n"));
    let notice = b"\n[diagnostics truncated at 1 MiB]\n";
    assert_eq!(output.stderr.len(), (1 << 20) + notice.len());
    assert_eq!(&output.stderr[(512 << 10)..][..notice.len()], notice);
}

#[test]
fn exact_limit_is_not_a_truncation() {
    let mut command = Command::new("sh");
    command.args(["-c", "dd if=/dev/zero bs=65536 count=16 1>&2 2>/dev/null"]);
    let output = run_bounded(&mut command, Duration::from_secs(5), "exact limit")
        .expect("read full diagnostic");
    assert!(output.status.success());
    assert_eq!(output.stderr.len(), 1 << 20);
    assert!(output.stderr.iter().all(|byte| *byte == 0));
}

#[test]
fn an_oversized_toolchain_result_is_classified_before_parsing() {
    let mut command = Command::new("sh");
    command.args([
        "-c",
        "dd if=/dev/zero bs=65536 count=1024 2>/dev/null && printf x",
    ]);
    let error = run_bounded(&mut command, Duration::from_secs(10), "probe")
        .expect_err("the byte beyond 64 MiB must reject the result");
    assert_eq!(budget::resource_limit_of(&error), Some("output-size"));
    assert!(error.ends_with("(probe)"));
}
