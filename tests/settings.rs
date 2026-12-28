use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::process::Command;

#[test]
fn settings_only_restart_the_service_after_a_valid_save() {
    let dir = std::env::temp_dir().join(format!("eyecare-test-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    for (name, script) in [
        (
            "gjs",
            r#"
            echo "$3 $4" > dialog
            [ "$CHOICE" = cancel ] && exit 0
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
    assert!(open("1 5"));
    assert_eq!(dialog(), "20 20\n");
    assert!(!dir.join("calls").exists());
    fs::create_dir_all(dir.join("systemd/user")).unwrap();
    fs::write(dir.join("systemd/user/eyecare.service"), "").unwrap();
    assert!(open("120 60"));
    assert_eq!(dialog(), "1 5\n");
    assert!(open("cancel"));
    assert_eq!(dialog(), "120 60\n");
    for invalid in ["0", "121", "invalid", "10 4", "10 61", "20 30 40"] {
        assert!(!open(invalid));
    }
    assert_eq!(fs::read_to_string(&interval).unwrap(), "120 60\n");
    assert_eq!(
        fs::read_to_string(dir.join("calls")).unwrap(),
        "--user restart eyecare.service\n"
    );
    fs::write(&interval, "15").unwrap();
    assert!(open("cancel"));
    assert_eq!(dialog(), "15 20\n");
    fs::write(interval, "broken").unwrap();
    assert!(open("cancel"));
    assert_eq!(dialog(), "20 20\n");
    fs::remove_dir_all(dir).unwrap();
}
