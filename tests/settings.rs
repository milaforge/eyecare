use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::process::Command;

#[test]
fn settings_only_restart_the_service_after_a_valid_save() {
    let dir = std::env::temp_dir().join(format!("eyecare-test-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    for (name, script) in [
        (
            "zenity",
            r#"
            [ "$1" = --scale ] || exit 0
            echo "$@" > dialog
            [ "$CHOICE" = cancel ] && exit 1
            echo "$CHOICE"
        "#,
        ),
        ("systemctl", r#"echo "$@" >> calls"#),
    ] {
        let path = dir.join(name);
        fs::write(&path, format!("#!/bin/sh\n{script}\n")).unwrap();
        fs::set_permissions(path, fs::Permissions::from_mode(0o700)).unwrap();
    }

    let open = |choice: &str| {
        Command::new(env!("CARGO_BIN_EXE_eyecare"))
            .current_dir(&dir)
            .env("XDG_CONFIG_HOME", &dir)
            .env("PATH", &dir)
            .env("CHOICE", choice)
            .output()
            .unwrap()
            .status
            .success()
    };
    let dialog = || fs::read_to_string(dir.join("dialog")).unwrap();
    let interval = dir.join("eyecare/interval");
    assert!(open("1"));
    assert!(dialog().contains("--value=20"));
    assert!(open("120"));
    assert!(dialog().contains("--value=1"));
    assert!(open("cancel"));
    assert!(dialog().contains("--value=120"));
    for invalid in ["0", "121", "invalid"] {
        assert!(!open(invalid));
    }
    assert_eq!(fs::read_to_string(&interval).unwrap(), "120\n");
    assert_eq!(
        fs::read_to_string(dir.join("calls")).unwrap(),
        "--user restart eyecare.service\n".repeat(2)
    );
    fs::write(interval, "broken").unwrap();
    assert!(open("cancel"));
    assert!(dialog().contains("--value=20"));
    fs::remove_dir_all(dir).unwrap();
}
