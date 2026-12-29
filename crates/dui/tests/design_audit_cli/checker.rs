//! Standalone project executable. Leave JSON parsing to the integration test.
use std::{
    env, fs,
    io::{self, Write},
};

fn main() -> io::Result<()> {
    let exe = env::current_exe()?;
    let name = exe.file_stem().expect("checker name").to_string_lossy();
    let mut calls = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open("calls")?;
    writeln!(calls, "{name}")?;
    fs::write(format!("{name}.json"), io::read_to_string(io::stdin())?)?;
    print!("{}", fs::read_to_string("response.json")?);
    Ok(())
}
