use std::fs;
use std::path::PathBuf;
use std::process::Command;

use rust_xlsxwriter::Workbook;

const BIN: &str = env!("CARGO_BIN_EXE_poriadok-cis");

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("poriadok-cis")
        .join("tests")
        .join("fixtures")
        .join(name)
}

fn temp_path(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join("poriadok-cis-tests");
    fs::create_dir_all(&dir).unwrap();
    dir.join(format!("{}-{name}", std::process::id()))
}

fn minimal_bad_header_workbook() -> Vec<u8> {
    let mut workbook = Workbook::new();
    let worksheet = workbook.add_worksheet();
    worksheet.set_name("Smer tam").unwrap();
    worksheet.write_string(0, 0, "Nonsense").unwrap();
    worksheet
        .write_string(1, 0, "Platí od 1.1.2026 do 2.1.2026")
        .unwrap();
    workbook.save_to_buffer().unwrap()
}

#[test]
fn cli_prints_json_and_exits_zero_for_a_valid_fixture() {
    let output = Command::new(BIN)
        .args([
            "parse",
            fixture("L709702_260604_114717.xlsx").to_str().unwrap(),
        ])
        .output()
        .unwrap();

    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let json: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(json["line"]["line_number"], "709702");
    assert!(String::from_utf8_lossy(&output.stderr).is_empty());
}

#[test]
fn cli_writes_pretty_json_to_an_output_file() {
    let path = temp_path("pretty.json");
    let output = Command::new(BIN)
        .args([
            "parse",
            fixture("L709702_260604_114717.xlsx").to_str().unwrap(),
            "--pretty",
            "--output",
            path.to_str().unwrap(),
        ])
        .output()
        .unwrap();

    assert!(output.status.success());
    assert!(output.stdout.is_empty());
    let text = fs::read_to_string(&path).unwrap();
    assert!(text.starts_with("{\n"));
    let _ = fs::remove_file(path);
}

#[test]
fn cli_exits_1_for_garbage_bytes() {
    let path = temp_path("garbage.xlsx");
    fs::write(&path, b"not an xlsx").unwrap();

    let output = Command::new(BIN)
        .args(["parse", path.to_str().unwrap()])
        .output()
        .unwrap();

    assert_eq!(output.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&output.stderr).contains("failed to read xlsx"));
    let _ = fs::remove_file(path);
}

#[test]
fn cli_exits_1_and_prints_error_diagnostics_to_stderr() {
    let path = temp_path("bad_header.xlsx");
    fs::write(&path, minimal_bad_header_workbook()).unwrap();

    let output = Command::new(BIN)
        .args(["parse", path.to_str().unwrap()])
        .output()
        .unwrap();

    assert_eq!(output.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("error header.line_title"),
        "stderr: {stderr}"
    );
    assert!(!output.stdout.is_empty());
    let _ = fs::remove_file(path);
}
