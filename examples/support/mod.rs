use serde_json::Value;
use std::{
    io::Write,
    process::{Command, Stdio},
};
pub fn cli(args: &[&str], input: &str) -> Vec<Value> {
    let mut child = Command::new("./akasha-cortex")
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(input.as_bytes())
        .unwrap();
    let out = child.wait_with_output().unwrap();
    let text = String::from_utf8(out.stdout).unwrap();
    assert!(out.status.success(), "{text}");
    text.lines()
        .map(|s| serde_json::from_str(s).unwrap())
        .collect()
}
