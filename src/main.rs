use std::error::Error;
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Output};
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

fn shell_call(method: &str, args: &[String]) -> std::io::Result<Output> {
    let method = format!("io.github.milaforge.EyeCare.{method}");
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
            &method,
        ])
        .args(args)
        .output()
}

fn overlay(seconds: u64) -> bool {
    shell_call("ShowBreak", &[seconds.to_string()]).is_ok_and(|output| output.status.success())
}

fn parse_remaining(reply: &str) -> Option<Duration> {
    let micros = reply
        .trim()
        .strip_prefix("(uint64 ")?
        .strip_suffix(",)")?
        .parse()
        .ok()?;
    Some(Duration::from_micros(micros))
}

fn schedule_overlay(schedule: Schedule) -> Option<Duration> {
    let output = shell_call(
        "ScheduleBreak",
        &[
            schedule.seconds.to_string(),
            schedule.minutes.to_string(),
            std::process::id().to_string(),
        ],
    )
    .ok()?;
    if !output.status.success() {
        return None;
    }
    parse_remaining(std::str::from_utf8(&output.stdout).ok()?)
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
    let mut next_banner = Instant::now() + interval;
    let mut using_overlay = false;
    loop {
        if let Some(left) = schedule_overlay(schedule) {
            using_overlay = true;
            // If the clock stopped just before the deadline, don't poll
            // indefinitely at whatever tiny interval was left.
            thread::sleep(left.max(Duration::from_secs(2)));
            continue;
        }

        // No compatible extension: keep the original monotonic banner timer.
        // Don't count unobserved time against an existing activity deadline.
        if using_overlay {
            using_overlay = false;
            next_banner = Instant::now() + interval;
        }
        let now = Instant::now();
        if now >= next_banner {
            next_banner = now + interval;
            if let Err(error) = notify(schedule.seconds) {
                eprintln!("{error}");
            }
        }
        // The daemon may start before Shell has loaded its extensions.
        thread::sleep(
            next_banner
                .saturating_duration_since(Instant::now())
                .min(Duration::from_secs(15)),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_gdbus_countdown_reply() {
        assert_eq!(
            parse_remaining("(uint64 123456,)\n"),
            Some(Duration::from_micros(123456))
        );
        assert_eq!(parse_remaining("(uint64 0,)"), Some(Duration::ZERO));
        assert!(parse_remaining("()").is_none());
    }
}
