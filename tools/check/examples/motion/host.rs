//! The Compose reference host shared by native recorders.
use std::{
    env, fs,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};
type Result<T> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;

pub fn run(cmd: &mut Command) -> Result<()> {
    let status = cmd.stdin(Stdio::null()).status()?;
    if !status.success() {
        return Err(format!("{:?} exited with {status}", cmd.get_program()).into());
    }
    Ok(())
}
pub fn command(name: &str, message: &str) -> Result<PathBuf> {
    env::var_os(name)
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
        .ok_or_else(|| message.to_owned().into())
}
pub fn copy_dir(source: &Path, target: &Path) -> Result<()> {
    fs::create_dir_all(target)?;
    for entry in fs::read_dir(source)? {
        let entry = entry?;
        let to = target.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy_dir(&entry.path(), &to)?;
        } else {
            fs::copy(entry.path(), to)?;
        }
    }
    Ok(())
}
fn version<'a>(text: &'a str, prefix: &str) -> &'a str {
    text.split_once(prefix)
        .and_then(|(_, v)| v.split_once('"'))
        .map_or("undefined", |(s, _)| s)
}
pub fn compose(root: &Path, class: &str, args: &[&Path]) -> Result<String> {
    let gradle = command(
        "DUI_GRADLE",
        "DUI_GRADLE must name the gradle command of an installed Gradle",
    )?;
    compose_with(root, class, args, gradle)
}
pub fn compose_with(root: &Path, class: &str, args: &[&Path], gradle: PathBuf) -> Result<String> {
    let java = command("JAVA_HOME", "JAVA_HOME must name a JDK 21")?;
    let host = root.join("scripts/platforms/compose-host");
    let project = root.join("target/compose-host/project");
    if project.join("src").exists() {
        fs::remove_dir_all(project.join("src"))?;
    }
    copy_dir(&host, &project)?;
    run(Command::new(gradle).current_dir(&project).args([
        "--no-daemon",
        "--quiet",
        "-Dorg.gradle.workers.max=4",
        "-Pkotlin.compiler.execution.strategy=in-process",
        "classpath",
    ]))?;
    let classpath = fs::read_to_string(project.join("build/classpath.txt"))?;
    run(Command::new(java.join("bin/java"))
        .arg("-cp")
        .arg(classpath)
        .arg(class)
        .args(args)
        .stdout(Stdio::null()))?;
    let build = fs::read_to_string(host.join("build.gradle.kts"))?;
    let release = fs::read_to_string(java.join("release"))?;
    let kotlin = version(&build, "kotlin(\"jvm\") version \"");
    let compose = version(&build, "id(\"org.jetbrains.compose\") version \"");
    let jdk = version(&release, "JAVA_RUNTIME_VERSION=\"");
    Ok(format!(
        "Measured by scripts/platforms/compose-host with ImageComposeScene, Compose Multiplatform {compose}, Kotlin {kotlin}, JDK {jdk}"
    ))
}
