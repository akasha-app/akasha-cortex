//! A script heuristic for Japanese and English, not general language identification.
#[derive(Default)]
pub(super) struct Centering(Option<[Vec<f32>; 2]>);

fn group(text: &str) -> Option<usize> {
    if text
        .chars()
        .any(|c| matches!(c,'ぁ'..='ヿ'|'一'..='鿿'|'ｦ'..='ﾟ'))
    {
        Some(0)
    } else if text.bytes().any(|c| c.is_ascii_alphabetic()) {
        Some(1)
    } else {
        None
    }
}
impl Centering {
    pub fn fit(texts: &[&str], vectors: &mut [Vec<f32>]) -> Self {
        let Some(first) = vectors.first() else {
            return Self::default();
        };
        let mut means = [vec![0.; first.len()], vec![0.; first.len()]];
        let mut counts = [0usize; 2];
        for (text, v) in texts.iter().zip(vectors.iter()) {
            if let Some(i) = group(text) {
                counts[i] += 1;
                for (x, y) in means[i].iter_mut().zip(v) {
                    *x += y;
                }
            }
        }
        if counts.contains(&0) || counts.contains(&1) {
            return Self::default();
        }
        for (mean, n) in means.iter_mut().zip(counts) {
            for x in mean {
                *x /= n as f32;
            }
        }
        let calibration = Self(Some(means));
        for (text, v) in texts.iter().zip(vectors) {
            *v = calibration.apply(text, std::mem::take(v));
        }
        calibration
    }
    pub fn apply(&self, text: &str, mut v: Vec<f32>) -> Vec<f32> {
        let Some(means) = &self.0 else { return v };
        let Some(i) = group(text) else { return v };
        let mean = &means[i];
        let norm = v
            .iter()
            .zip(mean)
            .map(|(x, y)| (x - y) * (x - y))
            .sum::<f32>()
            .sqrt();
        if norm > f32::EPSILON {
            for (x, y) in v.iter_mut().zip(mean) {
                *x = (*x - y) / norm;
            }
        }
        v
    }
}
