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
