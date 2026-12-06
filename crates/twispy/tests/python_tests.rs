#[test]
fn pytest() {
    let test_run = if cfg!(target_os = "linux") {
        std::process::Command::new("sh")
            .arg("-c")
            .arg("uv run pytest")
            .output()
    } else if cfg!(target_os = "windows") {
        std::process::Command::new("cmd")
            .arg("/C")
            .arg("uv run pytest")
            .output()
    } else if cfg!(target_os = "macos") {
        std::process::Command::new("sh")
            .arg("-c")
            .arg("uv run pytest")
            .output()
    } else {
        panic!("unsupported os")
    };
    test_run.unwrap();
}
