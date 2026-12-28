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
        [arg] if arg == "--test" => notify(20),
        [arg] if arg == "--test-overlay" => preview(),
        _ => Err("Usage: eyecare [--run | --test | --test-overlay]".into()),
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

fn config_home() -> Result<PathBuf> {
    let base = match env::var_os("XDG_CONFIG_HOME").map(PathBuf::from) {
        Some(path) if path.is_absolute() => path,
        _ => PathBuf::from(env::var_os("HOME").ok_or("HOME is unset")?).join(".config"),
    };
    Ok(base)
}

#[derive(Clone, Copy)]
struct Schedule {
    minutes: u64,
    seconds: u64,
}

const DEFAULT: Schedule = Schedule {
    minutes: 20,
    seconds: 20,
};

fn parse(text: &str) -> Result<Schedule> {
    let mut fields = text.split_whitespace();
    let minutes = fields.next().ok_or("Missing interval")?.parse()?;
    // Older versions saved just the interval.
    let seconds = fields
        .next()
        .map(str::parse)
        .transpose()?
        .unwrap_or(DEFAULT.seconds);
    if !(1..=120).contains(&minutes) || !(5..=60).contains(&seconds) || fields.next().is_some() {
        return Err("Expected 1–120 minutes and 5–60 seconds.".into());
    }
    Ok(Schedule { minutes, seconds })
}

fn load(path: &Path) -> Result<Schedule> {
    match fs::read_to_string(path) {
        Ok(text) => match parse(&text) {
            Ok(n) => Ok(n),
            Err(_) => {
                eprintln!("Invalid interval in {}; using 20 minutes", path.display());
                Ok(DEFAULT)
            }
        },
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(DEFAULT),
        Err(e) => Err(format!("Cannot read {}: {e}", path.display()).into()),
    }
}

fn settings() -> Result<()> {
    let home = config_home()?;
    let path = home.join("eyecare/interval");
    let schedule = load(&path)?;
    let dialog = Command::new("gjs")
        .args(["-c", include_str!("settings.js")])
        .arg(schedule.minutes.to_string())
        .arg(schedule.seconds.to_string())
        .output()?;
    if !dialog.status.success() {
        return Err(format!(
            "Settings dialog failed: {}",
            String::from_utf8_lossy(&dialog.stderr)
        )
        .into());
    }
    if dialog.stdout.is_empty() {
        return Ok(());
    }
    let schedule = parse(std::str::from_utf8(&dialog.stdout)?)?;
    fs::create_dir_all(path.parent().unwrap())?;
    let temp = path.with_extension(std::process::id().to_string());
    let mut file = fs::File::create_new(&temp)?;
    writeln!(file, "{} {}", schedule.minutes, schedule.seconds)?;
    fs::rename(temp, path)?;

    if !home.join("systemd/user/eyecare.service").is_file() {
        return Ok(());
    }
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

fn overlay(seconds: u64) -> bool {
    Command::new("gdbus")
        .args([
            "call",
            "--session",
            "--timeout",
            "3",
            "--dest",
            "org.gnome.Shell",
            "--object-path",
            "/io/github/milaforge/EyeCare",
            "--method",
            "io.github.milaforge.EyeCare.ShowBreak",
        ])
        .arg(seconds.to_string())
        .output()
        .is_ok_and(|output| output.status.success())
}

fn preview() -> Result<()> {
    let seconds = load(&config_home()?.join("eyecare/interval"))?.seconds;
    if overlay(seconds) {
        return Ok(());
    }
    eprintln!("EyeCare extension unavailable; previewing with GTK windows.");
    let status = Command::new("timeout")
        .arg(format!("{}s", seconds + 5))
        .args(["gjs", "-c", include_str!("preview.js")])
        .arg(seconds.to_string())
        .status()?;
    if !status.success() {
        return Err(format!("Preview failed: {status}").into());
    }
    Ok(())
}

fn notify(seconds: u64) -> Result<()> {
    let status = Command::new("timeout")
        .args([
            "10s",
            "notify-send",
            "--app-name=EyeCare",
            "--icon=alarm-symbolic",
            "--transient",
            "Time for an eye break",
        ])
        .arg(format!(
            "Look at something at least 6 metres away for {seconds} seconds."
        ))
        .status()?;
    if !status.success() {
        return Err(format!("Notification failed: {status}").into());
    }
    Ok(())
}

fn run() -> Result<()> {
    let schedule = load(&config_home()?.join("eyecare/interval"))?;
    let interval = Duration::from_secs(schedule.minutes * 60);
    let mut next = Instant::now() + interval;
    loop {
        thread::sleep(next.saturating_duration_since(Instant::now()));
        // Schedule from this wake, not from completion of the notification.
        next = Instant::now() + interval;
        if overlay(schedule.seconds) {
            continue;
        }
        if let Err(error) = notify(schedule.seconds) {
            eprintln!("{error}");
        }
    }
}
