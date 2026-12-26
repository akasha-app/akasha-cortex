use crate::{Answer, error::Failure, request};
use serde_json::{Value, json};
use std::{ffi::OsString, fs, io::Write, path::Path};

pub fn run(args: &[OsString]) -> Answer<Value> {
    match args {
        [cmd, dir] if cmd == "skills" => {
            for (name, body) in [
                (
                    "akasha-cortex",
                    include_str!("../skills/akasha-cortex/SKILL.md"),
                ),
                (
                    "akasha-cortex-dream",
                    include_str!("../skills/akasha-cortex-dream/SKILL.md"),
                ),
            ] {
                let folder = Path::new(dir).join(name);
                let file = folder.join("SKILL.md");
                if folder.is_symlink() || file.is_symlink() {
                    return Err("skill_conflict".into());
                }
                if file.exists() {
                    if fs::read(&file).map_err(|_| "install_error")? != body.as_bytes() {
                        return Err("skill_conflict".into());
                    }
                    continue;
                }
                fs::create_dir_all(&folder).map_err(|_| "install_error")?;
                let mut tmp =
                    tempfile::NamedTempFile::new_in(&folder).map_err(|_| "install_error")?;
                tmp.write_all(body.as_bytes())
                    .map_err(|_| "install_error")?;
                tmp.persist_noclobber(file).map_err(|_| "install_error")?;
            }
            Ok(json!({"installed":["akasha-cortex","akasha-cortex-dream"]}))
        }
        #[cfg(feature = "local-search")]
        [cmd] if cmd == "model" => model(),
        #[cfg(not(feature = "local-search"))]
        [cmd] if cmd == "model" => Err("local_search_disabled".into()),
        _ => Err(
            Failure::malformed("the arguments are not of the expected form")
                .with("accepts", request::arguments("install")),
        ),
    }
}

#[cfg(feature = "local-search")]
fn model() -> Answer<Value> {
    let dest = akasha_cortex_language::default_model(&crate::root::cache()?);
    let parent = dest.parent().unwrap();
    if parent.is_symlink() || dest.is_symlink() {
        return Err("invalid_configuration".into());
    }
    fs::create_dir_all(parent).map_err(|_| "install_error")?;
    let stage = if dest.try_exists().map_err(|_| "install_error")? {
        None
    } else {
        Some(tempfile::tempdir_in(parent).map_err(|_| "install_error")?)
    };
    const BASE: &str = "https://huggingface.co/Xenova/multilingual-e5-small/resolve/761b726dd34fb83930e26aab4e9ac3899aa1fa78";
    for (remote, name, expected) in [
        (
            "onnx/model_int8.onnx",
            "model.onnx",
            "4d24e2bc01a447951524466ef533e52944bf48509e6552810bcee1a2711cb02c",
        ),
        (
            "tokenizer.json",
            "tokenizer.json",
            "0b44a9d7b51c3c62626640cda0e2c2f70fdacdc25bbbd68038369d14ebdf4c39",
        ),
    ] {
        let path = stage
            .as_ref()
            .map_or(dest.as_path(), |dir| dir.path())
            .join(name);
        if stage.is_some() {
            let mut response = ureq::get(format!("{BASE}/{remote}"))
                .config()
                .https_only(true)
                .build()
                .call()
                .map_err(|_| "download_error")?;
            let mut file = fs::File::create(&path).map_err(|_| "install_error")?;
            std::io::copy(&mut response.body_mut().as_reader(), &mut file)
                .map_err(|_| "download_error")?;
        }
        if path.is_symlink() || !path.is_file() {
            return Err("invalid_model".into());
        }
        let digest = akasha_cortex_language::file_hash(&path).map_err(|_| "invalid_model")?;
        if digest
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<String>()
            != expected
        {
            return Err("invalid_model".into());
        }
    }
    if let Some(dir) = stage {
        fs::rename(dir.path(), dest).map_err(|_| "install_error")?;
    }
    Ok(json!({"installed":"multilingual-e5-small-int8"}))
}
