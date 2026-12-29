use std::{
    io::Write,
    process::{Command, Stdio},
};
fn app() -> Command {
    Command::new(env!("CARGO_BIN_EXE_textpaint"))
}
#[test]
fn utf16_stdin_and_json() {
    let mut child = app()
        .args([
            "--file",
            "-",
            "--json",
            "-",
            "--styles",
            "examples/style.json",
            "--size",
            "37",
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let bytes: Vec<_> = "\u{feff}বাংলা"
        .encode_utf16()
        .flat_map(u16::to_le_bytes)
        .collect();
    child.stdin.take().unwrap().write_all(&bytes).unwrap();
    let result = child.wait_with_output().unwrap();
    assert!(result.status.success());
    let v: serde_json::Value = serde_json::from_slice(&result.stdout).unwrap();
    assert_eq!(v["lines"][0]["end"], "বাংলা".len());
    assert_eq!(v["missing"], 0);
    assert_eq!(v["style"]["size"], 37.0);
    assert_eq!(v["style"]["weight"], 700)
}
#[test]
fn invalid_arguments_fail() {
    for args in [
        vec!["--text", "a", "--size", "NaN"],
        vec!["--demo", "--text", "also"],
        vec!["--demo", "--no-bundle"],
        vec!["--size"],
        vec!["--demo", "--png", "a", "--json", "a"],
    ] {
        let output = app().args(args).output().unwrap();
        assert!(!output.status.success());
        assert!(String::from_utf8_lossy(&output.stderr).starts_with("textpaint:"))
    }
}
#[test]
fn demo_png() {
    let path = std::env::temp_dir().join(format!("textpaint-test-{}.png", std::process::id()));
    let out = app().args(["--demo", "--png"]).arg(&path).output().unwrap();
    assert!(out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("0 missing"));
    let data = std::fs::read(&path).unwrap();
    std::fs::remove_file(path).unwrap();
    assert!(data.starts_with(b"\x89PNG\r\n\x1a\n"))
}
