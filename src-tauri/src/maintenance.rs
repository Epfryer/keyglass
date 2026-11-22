//! Bounded, in-memory diagnostics and explicit per-user Windows startup registration.
use std::sync::Mutex;
static PROBLEMS: Mutex<Vec<String>> = Mutex::new(Vec::new());
const RUN: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";

pub fn record(msg: &str) {
    let lower = msg.to_lowercase();
    if !["failed", "could not", "corrupt", "panic:", "unhandled:", "error:"].iter().any(|s| lower.contains(s)) { return; }
    let mut problems = PROBLEMS.lock().unwrap_or_else(|e| e.into_inner());
    let text: String = msg.chars().take(600).collect();
    if !problems.contains(&text) { problems.push(text); }
    if problems.len() > 8 { problems.remove(0); }
}
pub fn diagnostics() -> Vec<String> { PROBLEMS.lock().unwrap_or_else(|e| e.into_inner()).clone() }

fn startup_args(exe: Option<&str>) -> Result<Vec<String>, String> {
    let mut args = match exe { Some(_) => vec!["add", RUN, "/v", "KeyGlass", "/t", "REG_SZ", "/d"], None => vec!["delete", RUN, "/v", "KeyGlass"] }.into_iter().map(str::to_string).collect::<Vec<_>>();
    if let Some(exe) = exe {
        if exe.contains('"') || exe.contains('\n') || exe.contains('\r') { return Err("Invalid startup program path".into()); }
        args.push(format!("\"{exe}\""));
    }
    args.push("/f".into());
    Ok(args)
}
fn reg(args: &[String]) -> Result<std::process::Output, String> {
    use std::os::windows::process::CommandExt;
    let system = std::env::var_os("SystemRoot").ok_or("Windows folder is not available")?;
    std::process::Command::new(std::path::PathBuf::from(system).join("System32/reg.exe"))
        .args(args).creation_flags(0x08000000).output().map_err(|e| e.to_string())
}
pub fn startup_enabled() -> Result<bool, String> {
    let result = reg(&["query".into(), RUN.into(), "/v".into(), "KeyGlass".into()])?;
    if result.status.success() { return Ok(true); }
    if result.status.code() == Some(1) { return Ok(false); }
    Err("Windows could not read the startup choice".into())
}
pub fn set_startup(on: bool) -> Result<(), String> {
    // Removing an already absent setting is a successful no-op.
    if !on && !startup_enabled()? { return Ok(()); }
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let text = exe.to_string_lossy();
    let result = reg(&startup_args(if on { Some(&text) } else { None })?)?;
    if !result.status.success() { return Err("Windows could not save the startup choice".into()); }
    if startup_enabled()? != on { return Err("Windows did not retain the startup choice".into()); }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn startup_is_per_user_and_quotes_paths_without_shell_execution() {
        let args = startup_args(Some(r"C:\Program Files\KeyGlass\keyglass.exe")).unwrap();
        assert_eq!(args[1], RUN);
        assert!(args.contains(&"\"C:\\Program Files\\KeyGlass\\keyglass.exe\"".to_string()));
        assert!(startup_args(Some("bad\"path")).is_err());
        let remove = startup_args(None).unwrap();
        assert_eq!(remove, ["delete", RUN, "/v", "KeyGlass", "/f"]);
    }
    #[test]
    fn diagnostics_ignore_normal_traces_and_bound_errors() {
        let before = diagnostics();
        record("debug: keyboard event harmless trace");
        assert_eq!(before, diagnostics());
        record("could not save settings: disk unavailable");
        assert!(diagnostics().iter().any(|s| s.contains("disk unavailable")));
        for i in 0..20 { record(&format!("test error: {i}")); }
        assert!(diagnostics().len() <= 8);
    }
}
