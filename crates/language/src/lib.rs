use ort::{session::Session, value::Tensor};
use rusqlite::{Connection, OptionalExtension};
use sha2::{Digest, Sha256};
use std::{
    env,
    fs::File,
    io::BufReader,
    path::{Path, PathBuf},
};
type Result<T> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;
pub struct Japanese(vibrato::Tokenizer);
impl Japanese {
    pub fn open() -> Result<Self> {
        let d = vibrato::Dictionary::read(BufReader::new(File::open(env::var("CORTEX_IPADIC")?)?))?;
        Ok(Self(vibrato::Tokenizer::new(d)))
    }
    pub fn terms(&self, text: &str) -> Vec<String> {
        let mut w = self.0.new_worker();
        let mut terms = vec![];
        for word in text.split_whitespace() {
            for chunk in word.chars().collect::<Vec<_>>().chunks(4096) {
                let sentence = chunk.iter().collect::<String>();
                w.reset_sentence(&sentence);
                w.tokenize();
                for i in 0..w.num_tokens() {
                    let t = w.token(i);
                    let mut parts = t.feature().split(',');
                    if matches!(parts.next(), Some("助詞" | "助動詞" | "記号")) {
                        continue;
                    }
                    terms.push(
                        parts
                            .nth(5)
                            .filter(|s| *s != "*")
                            .unwrap_or(t.surface())
                            .to_lowercase(),
                    );
                }
            }
        }
        terms
    }
}

fn pool(data: &[f32], mask: &[i64]) -> Result<Vec<f32>> {
    if mask.is_empty() || !data.len().is_multiple_of(mask.len()) || data.is_empty() {
        return Err("invalid tensor".into());
    }
    let mut v = vec![0.; data.len() / mask.len()];
    for (row, &valid) in data.chunks_exact(v.len()).zip(mask) {
        if valid != 0 {
            for (a, b) in v.iter_mut().zip(row) {
                *a += b;
            }
        }
    }
    let norm = v.iter().map(|a| a * a).sum::<f32>().sqrt();
    if !norm.is_finite() || norm == 0. {
        return Err("invalid vector".into());
    }
    for x in &mut v {
        *x /= norm
    }
    Ok(v)
}
pub fn default_model(dir: &Path) -> PathBuf {
    dir.join("models/multilingual-e5-small-int8")
}
fn model_path(dir: &Path, selected: Option<PathBuf>) -> PathBuf {
    selected.unwrap_or_else(|| default_model(dir))
}

pub fn file_hash(path: &Path) -> std::io::Result<[u8; 32]> {
    use std::io::Read;
    let mut f = File::open(path)?;
    let mut hash = Sha256::new();
    let mut buf = [0; 65536];
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 {
            return Ok(hash.finalize().into());
        }
        hash.update(&buf[..n]);
    }
}

#[derive(serde::Deserialize, serde::Serialize)]
#[serde(default, deny_unknown_fields)]
struct Settings {
    center_languages: bool,
    query_prefix: String,
    passage_prefix: String,
    max_tokens: usize,
    pad_id: u32,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            center_languages: true,
            query_prefix: "query: ".into(),
            passage_prefix: "passage: ".into(),
            max_tokens: 512,
            pad_id: 1,
        }
    }
}
impl Settings {
    fn read(path: &Path) -> Result<Self> {
        let file = match File::open(path.join("cortex.json")) {
            Ok(f) => f,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Self::default()),
            Err(e) => return Err(e.into()),
        };
        let settings: Self = serde_json::from_reader(file)?;
        if settings.max_tokens == 0 {
            return Err("invalid max_tokens".into());
        }
        Ok(settings)
    }
    fn fingerprint(&self) -> Sha256 {
        Sha256::new()
            .chain_update(b"masked-mean-v2-ort-1.31.0")
            .chain_update(serde_json::to_vec(self).expect("scalar settings"))
    }
}
fn width(shape: &[i64]) -> Result<usize> {
    match shape {
        [_, _, n] if *n > 0 && *n <= isize::MAX as i64 / 4 => Ok(*n as usize),
        _ => Err("expected token embeddings with a fixed width".into()),
    }
}

fn cache(dir: &Path) -> Result<Connection> {
    let file = dir.join("embeddings.sqlite3");
    if file.is_symlink() {
        return Err("unsafe cache".into());
    }
    let db = Connection::open(file)?;
    // A deleted vector leaves the disk too: it says something about the text.
    db.execute_batch(
        "PRAGMA secure_delete=ON;
         CREATE TABLE IF NOT EXISTS vectors(k BLOB PRIMARY KEY,v BLOB NOT NULL,text BLOB NOT NULL)",
    )?;
    Ok(db)
}

fn text_hash(text: &str) -> Vec<u8> {
    Sha256::digest(text.as_bytes()).to_vec()
}

/// Drop the vectors of these texts.
pub fn forget(dir: &Path, texts: &[String]) -> Result<()> {
    if !dir.join("embeddings.sqlite3").try_exists()? {
        return Ok(());
    }
    let mut db = cache(dir)?;
    let tx = db.transaction()?;
    for text in texts {
        tx.execute("DELETE FROM vectors WHERE text=?", [text_hash(text)])?;
    }
    tx.commit()?;
    Ok(())
}

mod centering;
pub use centering::Centering;

pub struct Encoder {
    settings: Settings,
    width: usize,
    session: Session,
    tok: tokenizers::Tokenizer,
    db: Connection,
    model: Sha256,
}
fn keep_only(db: &mut Connection, texts: &[&str]) -> Result<()> {
    let wanted: std::collections::HashSet<_> = texts.iter().map(|t| text_hash(t)).collect();
    let kept: Vec<Vec<u8>> = db
        .prepare("SELECT DISTINCT text FROM vectors")?
        .query_map([], |row| row.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    let tx = db.transaction()?;
    for text in kept.iter().filter(|text| !wanted.contains(*text)) {
        tx.execute("DELETE FROM vectors WHERE text=?", [text])?;
    }
    tx.commit()?;
    Ok(())
}

impl Encoder {
    pub fn configured(dir: &Path) -> std::io::Result<bool> {
        if env::var_os("CORTEX_MODEL").is_some() {
            return Ok(true);
        }
        default_model(dir).try_exists()
    }
    pub fn open(dir: &Path) -> Result<Self> {
        let path = model_path(dir, env::var_os("CORTEX_MODEL").map(Into::into));
        if !path.is_absolute() {
            return Err("expected absolute model path".into());
        }
        Self::open_model(dir, &path)
    }
    /// Local encoders with masked mean pooling.
    pub fn open_model(dir: &Path, path: &Path) -> Result<Self> {
        let env = ort::init().build()?;
        let settings = Settings::read(path)?;
        let mut model = settings.fingerprint();
        for name in ["model.onnx", "tokenizer.json"] {
            model.update(file_hash(&path.join(name))?);
        }
        let session = Session::builder(&env)?
            .with_auto_device(ort::session::builder::AutoDevicePolicy::PreferCPU)
            .map_err(|_| "cpu")?
            .with_intra_threads(4)
            .map_err(|_| "threads")?
            .commit_from_file(path.join("model.onnx"))?;
        let width = width(
            session
                .outputs()
                .first()
                .and_then(|o| o.dtype().tensor_shape())
                .ok_or("missing token embeddings")?,
        )?;
        let mut tok = tokenizers::Tokenizer::from_file(path.join("tokenizer.json"))?;
        tok.with_padding(None);
        use tokenizers::PostProcessor;
        if tok
            .get_post_processor()
            .is_some_and(|p| p.added_tokens(false) >= settings.max_tokens)
        {
            return Err("no room for text tokens".into());
        }
        tok.with_truncation(Some(tokenizers::TruncationParams {
            max_length: settings.max_tokens,
            ..Default::default()
        }))?;
        let db = cache(dir)?;
        Ok(Self {
            settings,
            width,
            session,
            tok,
            db,
            model,
        })
    }
    fn infer(&mut self, batch: &[(usize, Vec<i64>)]) -> Result<Vec<Vec<f32>>> {
        let len = batch
            .iter()
            .map(|(_, ids)| ids.len())
            .max()
            .ok_or("empty")?;
        if len == 0 {
            return Err("empty tokens".into());
        }
        let shape = [batch.len(), len];
        let mut input = vec![i64::from(self.settings.pad_id); len * batch.len()];
        let mut mask = vec![0i64; input.len()];
        for (i, (_, ids)) in batch.iter().enumerate() {
            let range = i * len..i * len + ids.len();
            input[range.clone()].copy_from_slice(ids);
            mask[range].fill(1);
        }
        let mut inputs = ort::inputs!["input_ids"=>Tensor::from_array((shape,input))?,"attention_mask"=>Tensor::from_array((shape,mask.clone()))?];
        if self
            .session
            .inputs()
            .iter()
            .any(|i| i.name() == "token_type_ids")
        {
            inputs.push((
                "token_type_ids".into(),
                Tensor::from_array((shape, vec![0i64; mask.len()]))?.into(),
            ));
        }
        let outputs = self.session.run(inputs)?;
        let (dims, data) = outputs[0].try_extract_tensor::<f32>()?;
        if **dims != [batch.len() as i64, len as i64, self.width as i64] {
            return Err("unexpected output".into());
        }
        data.chunks_exact(self.width * len)
            .zip(mask.chunks_exact(len))
            .map(|(d, m)| pool(d, m))
            .collect()
    }
    /// Encode literal inputs (including any model-specific prefix) without cache reads or writes.
    pub fn encode_uncached(&mut self, texts: &[&str]) -> Result<Vec<Vec<f32>>> {
        let mut result = vec![vec![]; texts.len()];
        let mut jobs = vec![];
        for (i, text) in texts.iter().enumerate() {
            let enc = self.tok.encode(*text, true)?;
            for part in std::iter::once(&enc).chain(enc.get_overflowing()) {
                jobs.push((i, part.get_ids().iter().copied().map(i64::from).collect()));
            }
        }
        jobs.sort_by_key(|(_, ids): &(usize, Vec<i64>)| ids.len());
        for batch in jobs.chunks(12) {
            for ((i, _), v) in batch.iter().zip(self.infer(batch)?) {
                result[*i].extend(v)
            }
        }
        for v in &mut result {
            if v.is_empty() {
                return Err("empty vector".into());
            }
            if v.len() > self.width {
                *v = pool(v, &vec![1; v.len() / self.width])?
            }
        }
        Ok(result)
    }
    /// A query is compared with the passages its calibration was fitted on.
    pub fn query(&mut self, text: &str, calibration: &Centering) -> Result<Vec<f32>> {
        let raw = self
            .encode_uncached(&[&format!("{}{text}", self.settings.query_prefix)])?
            .remove(0);
        Ok(calibration.apply(text, raw))
    }
    /// Fit on this snapshot only. The cache contains uncentered vectors.
    pub fn index(&mut self, texts: &[&str]) -> Result<(Vec<Vec<f32>>, Centering)> {
        let mut vectors = self.cached(texts, self.settings.center_languages)?;
        let calibration = if self.settings.center_languages {
            Centering::fit(texts, &mut vectors)
        } else {
            Centering::default()
        };
        Ok((vectors, calibration))
    }
    /// Drop the vectors of every other text.
    pub fn keep_only(&mut self, texts: &[&str]) -> Result<()> {
        keep_only(&mut self.db, texts)
    }
    pub fn passages(&mut self, texts: &[&str]) -> Result<Vec<Vec<f32>>> {
        self.cached(texts, false)
    }
    fn cached(&mut self, texts: &[&str], symmetric: bool) -> Result<Vec<Vec<f32>>> {
        let prefix = if symmetric {
            self.settings.query_prefix.clone()
        } else {
            self.settings.passage_prefix.clone()
        };
        let mut out = Vec::with_capacity(texts.len());
        for batch in texts.chunks(192) {
            let mut missing = vec![];
            for text in batch {
                let key = self
                    .model
                    .clone()
                    .chain_update([u8::from(symmetric)])
                    .chain_update(text.as_bytes())
                    .finalize()
                    .to_vec();
                let hit: Option<Vec<u8>> = self
                    .db
                    .query_row("SELECT v FROM vectors WHERE k=?", [&key], |r| r.get(0))
                    .optional()?;
                if let Some(bytes) = hit.filter(|b| b.len() == self.width * 4) {
                    out.push(
                        bytes
                            .as_chunks::<4>()
                            .0
                            .iter()
                            .map(|b| f32::from_le_bytes(*b))
                            .collect(),
                    );
                } else {
                    missing.push((out.len(), key, *text));
                    out.push(vec![]);
                }
            }
            if missing.is_empty() {
                continue;
            }
            let prefixed: Vec<_> = missing.iter().map(|m| format!("{prefix}{}", m.2)).collect();
            let vectors =
                self.encode_uncached(&prefixed.iter().map(String::as_str).collect::<Vec<_>>())?;
            let tx = self.db.transaction()?;
            for ((i, key, text), v) in missing.into_iter().zip(vectors) {
                let bytes: Vec<u8> = v.iter().flat_map(|x| x.to_le_bytes()).collect();
                tx.execute(
                    "INSERT OR IGNORE INTO vectors VALUES(?,?,?)",
                    [key, bytes, text_hash(text)],
                )?;
                out[i] = v;
            }
            tx.commit()?;
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn centers_queries_and_documents_in_the_same_space() {
        let texts = ["one", "two", "日本語 A", "仮名"];
        let mut v = vec![vec![2., 1.], vec![0., 1.], vec![2., 9.], vec![0., 9.]];
        let c = Centering::fit(&texts, &mut v);
        assert_eq!(
            v,
            vec![vec![1., 0.], vec![-1., 0.], vec![1., 0.], vec![-1., 0.]]
        );
        assert_eq!(c.apply("日本語", vec![2., 9.]), v[2]);
        assert_eq!(c.apply("123", vec![0., 1.]), vec![0., 1.]);
    }
    #[test]
    fn small_or_collapsed_groups_stay_finite() {
        for texts in [
            vec![],
            vec!["a", "b"],
            vec!["あ", "b"],
            vec!["あ", "い", "a", "b"],
        ] {
            let mut v = vec![vec![1., 0.]; texts.len()];
            let raw = v.clone();
            let c = Centering::fit(&texts, &mut v);
            assert_eq!(v, raw);
            assert_eq!(c.apply("あ", vec![1., 0.]), vec![1., 0.]);
        }
    }
    #[test]
    fn model_selection_uses_explicit_or_local_int8() {
        let root = Path::new("store");
        assert_eq!(
            model_path(root, None),
            root.join("models/multilingual-e5-small-int8")
        );
        assert_eq!(model_path(root, Some("chosen".into())), Path::new("chosen"));
    }

    #[test]
    fn settings_follow_model_and_separate_cache_entries() {
        let dir = tempfile::tempdir().unwrap();
        let settings = Settings::read(dir.path()).unwrap();
        assert_eq!(settings.query_prefix, "query: ");
        assert_eq!(settings.passage_prefix, "passage: ");
        let file = dir.path().join("cortex.json");
        std::fs::write(&file, r#"{"query_prefix":"","passage_prefix":""}"#).unwrap();
        let plain = Settings::read(dir.path()).unwrap();
        assert_eq!(plain.passage_prefix, "");
        assert_eq!(plain.max_tokens, 512);
        assert_ne!(
            settings.fingerprint().finalize(),
            plain.fingerprint().finalize()
        );
        for bad in [r#"{"max_tokens":0}"#, r#"{"passage_prefx":""}"#, "bad"] {
            std::fs::write(&file, bad).unwrap();
            assert!(Settings::read(dir.path()).is_err());
        }
    }

    #[test]
    fn accepts_static_token_widths_only() {
        assert_eq!(width(&[-1, -1, 768]).unwrap(), 768);
        assert!(width(&[-1, 384]).is_err());
        assert!(width(&[-1, -1, -1]).is_err());
    }

    #[test]
    fn vectors_stay_only_as_long_as_their_text() {
        let dir = tempfile::tempdir().unwrap();
        let mut db = cache(dir.path()).unwrap();
        for text in ["ink", "reed", "frost"] {
            db.execute(
                "INSERT INTO vectors VALUES(?,x'00',?)",
                [text.as_bytes().to_vec(), text_hash(text)],
            )
            .unwrap();
        }
        let left = |db: &Connection| -> i64 {
            db.query_row("SELECT count(*) FROM vectors", [], |r| r.get(0))
                .unwrap()
        };
        keep_only(&mut db, &["ink", "reed"]).unwrap();
        assert_eq!(left(&db), 2);
        forget(dir.path(), &["ink".into(), "unknown".into()]).unwrap();
        assert_eq!(left(&db), 1);
    }

    #[test]
    fn mean_pool_skips_padding_and_normalizes() {
        let v = pool(&[2., 0., 0., 2., 9., 9.], &[1, 1, 0]).unwrap();
        assert!((v[0] - 0.5f32.sqrt()).abs() < 0.0001);
        assert_eq!(v[0], v[1]);
        assert!(pool(&[0., 0.], &[1]).is_err());
    }
    #[test]
    #[ignore = "requires local IPADIC and multilingual E5 resources"]
    fn real_language_models() {
        let dir = tempfile::tempdir().unwrap();
        let analyzer = Japanese::open().unwrap();
        assert!(analyzer.terms("荷物を送った").contains(&"送る".to_string()));
        let mut encoder = Encoder::open(dir.path()).unwrap();
        let v = encoder
            .passages(&["配送コストを削減する", "ピアノを弾く"])
            .unwrap();
        let q = encoder
            .query("送料を抑えたい", &Centering::default())
            .unwrap();
        let dot = |x: &Vec<f32>| x.iter().zip(&q).map(|(a, b)| a * b).sum::<f32>();
        assert_eq!(q.len(), 384);
        assert!(dot(&v[0]) > dot(&v[1]));
        assert_eq!(
            encoder.passages(&["配送コストを削減する"]).unwrap()[0],
            v[0]
        );
    }
}
