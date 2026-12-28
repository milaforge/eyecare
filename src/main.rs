use std::error::Error;
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};
use std::time::{Duration, Instant};
use std::{env, fs, thread};

type Result<T> = std::result::Result<T, Box<dyn Error>>;

fn main() -> ExitCode {
    let args: Vec<_> = env::args_os().skip(1).collect();
    let result = match args.as_slice() {
        [] => settings(),
        [arg] if arg == "--run" => run(),
        [arg] if arg == "--test" => remind(),
        _ => Err("Usage: eyecare [--run | --test]".into()),
    };
    if let Err(error) = result {
        eprintln!("EyeCare: {error}");
        if args.is_empty() {
            let _ = Command::new("zenity")
                .args(["--error", "--title=EyeCare", "--no-markup"])
                .arg(format!("--text={error}"))
                .status();
        }
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}

fn config_path() -> Result<PathBuf> {
    let base = match env::var_os("XDG_CONFIG_HOME").map(PathBuf::from) {
        Some(path) if path.is_absolute() => path,
        _ => PathBuf::from(env::var_os("HOME").ok_or("HOME is unset")?).join(".config"),
    };
    Ok(base.join("eyecare/interval"))
}

fn minutes(text: &str) -> Result<u64> {
    match text.trim().parse() {
        Ok(n @ 1..=120) => Ok(n),
        _ => Err("Choose an interval between 1 and 120 minutes.".into()),
    }
}

fn load(path: &Path) -> Result<u64> {
    match fs::read_to_string(path) {
        Ok(text) => match minutes(&text) {
            Ok(n) => Ok(n),
            Err(_) => {
                eprintln!("Invalid interval in {}; using 20 minutes", path.display());
                Ok(20)
            }
        },
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(20),
        Err(e) => Err(format!("Cannot read {}: {e}", path.display()).into()),
    }
}

fn settings() -> Result<()> {
    let path = config_path()?;
    let dialog = Command::new("zenity")
        .args([
            "--scale",
            "--title=EyeCare",
            "--text=Minutes between eye breaks\nSaving starts a new interval.",
            "--width=400",
            "--min-value=1",
            "--max-value=120",
            "--step=1",
            "--ok-label=Save",
        ])
        .arg(format!("--value={}", load(&path)?))
        .output()?;
    if dialog.status.code() == Some(1) {
        std::io::stderr().write_all(&dialog.stderr)?;
        return Ok(());
    }
    if !dialog.status.success() {
        return Err(format!(
            "Settings dialog failed: {}",
            String::from_utf8_lossy(&dialog.stderr)
        )
        .into());
    }
    let interval = minutes(std::str::from_utf8(&dialog.stdout)?)?;
    fs::create_dir_all(path.parent().unwrap())?;
    let temp = path.with_extension(std::process::id().to_string());
    let mut file = fs::File::create_new(&temp)?;
    writeln!(file, "{interval}")?;
    fs::rename(temp, path)?;

    let status = Command::new("systemctl")
        .args(["--user", "restart", "eyecare.service"])
        .status()?;
    if !status.success() {
        return Err(
            "Interval saved, but EyeCare could not start. Run install.sh from your GNOME session."
                .into(),
        );
    }
    Ok(())
}

fn remind() -> Result<()> {
    let status = Command::new("timeout")
        .args([
            "10s",
            "notify-send",
            "--app-name=EyeCare",
            "--icon=alarm-symbolic",
            "--transient",
            "Time for an eye break",
            "Look at something at least 6 metres away for 20 seconds.",
        ])
        .status()?;
    if !status.success() {
        return Err(format!("Notification failed: {status}").into());
    }
    Ok(())
}

fn run() -> Result<()> {
    let interval = Duration::from_secs(load(&config_path()?)? * 60);
    let mut next = Instant::now() + interval;
    loop {
        thread::sleep(next.saturating_duration_since(Instant::now()));
        // Schedule from this wake, not from completion of the notification.
        next = Instant::now() + interval;
        if let Err(error) = remind() {
            eprintln!("{error}");
        }
    }
}
