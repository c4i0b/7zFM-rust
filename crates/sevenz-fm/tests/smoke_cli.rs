use std::process::Command;

const SUCCESS_LINE: &str = "smoke ok: add, list, extract, test";

#[test]
fn the_binary_runs_the_real_7zz_smoke_headlessly() {
    let output = Command::new(env!("CARGO_BIN_EXE_7zfm-rust"))
        .arg("--smoke")
        .output()
        .expect("run the binary with --smoke");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        output.status.success(),
        "status: {:?}\nstdout: {stdout}\nstderr: {stderr}",
        output.status
    );
    assert!(
        stdout.lines().any(|line| line == SUCCESS_LINE),
        "stdout: {stdout}\nstderr: {stderr}"
    );
}
