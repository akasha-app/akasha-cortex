use std::{fs, process::Command};

fn cli() -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_akasha-cortex"));
    cmd.arg("install").env_remove("CORTEX_MODEL");
    cmd
}

#[test]
fn skills_are_self_contained_repeatable_and_preserve_edits() {
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path().join("skills");
    let install = || {
        cli()
            .arg("skills")
            .arg(&dir)
            .current_dir(temp.path())
            .env("AKASHA_DIR", "relative")
            .output()
            .unwrap()
    };
    for _ in 0..2 {
        assert!(install().status.success());
    }
    for name in ["akasha-cortex", "akasha-cortex-dream"] {
        let file = format!("{name}/SKILL.md");
        assert_eq!(
            fs::read(dir.join(&file)).unwrap(),
            fs::read(format!("skills/{file}")).unwrap()
        );
    }
    let file = dir.join("akasha-cortex/SKILL.md");
    fs::write(&file, "custom").unwrap();
    assert!(!install().status.success());
    assert_eq!(fs::read_to_string(file).unwrap(), "custom");
}

#[cfg(feature = "local-search")]
#[test]
fn model_install_rejects_corruption_without_downloading_or_overwriting() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp
        .path()
        .join("cortex/cache/models/multilingual-e5-small-int8");
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        fs::DirBuilder::new()
            .mode(0o700)
            .recursive(true)
            .create(&path)
            .unwrap();
    }
    #[cfg(not(unix))]
    fs::create_dir_all(&path).unwrap();
    let file = path.join("model.onnx");
    fs::write(&file, "bad").unwrap();
    let out = cli()
        .arg("model")
        .env("AKASHA_DIR", temp.path())
        .env("PATH", "")
        .output()
        .unwrap();
    assert!(!out.status.success());
    assert_eq!(
        serde_json::from_slice::<serde_json::Value>(&out.stdout).unwrap()["error"]["code"],
        "invalid_model"
    );
    assert_eq!(fs::read_to_string(file).unwrap(), "bad");
}

#[cfg(feature = "local-search")]
#[test]
#[ignore = "downloads the pinned model over HTTPS"]
fn model_installs_without_external_commands() {
    let temp = tempfile::tempdir().unwrap();
    let out = cli()
        .arg("model")
        .env("AKASHA_DIR", temp.path())
        .env("PATH", temp.path())
        .output()
        .unwrap();
    assert!(out.status.success(), "{out:?}");
    let dir = temp
        .path()
        .join("cortex/cache/models/multilingual-e5-small-int8");
    assert!(dir.join("model.onnx").is_file());
    assert!(dir.join("tokenizer.json").is_file());
}
