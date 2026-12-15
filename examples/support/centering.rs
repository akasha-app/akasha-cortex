type V = Vec<f32>;
pub fn center(v: &[f32], mean: &[f32]) -> V {
    let delta: V = v.iter().zip(mean).map(|(x, y)| x - y).collect();
    let len = delta.iter().map(|x| x * x).sum::<f32>().sqrt();
    assert!(len > 0.);
    delta.iter().map(|x| x / len).collect()
}
pub fn means(vectors: &[V], labels: &[usize], split: bool) -> [V; 2] {
    std::array::from_fn(|lang| {
        let mut total = vec![0.; vectors[0].len()];
        let mut n = 0;
        for (v, &l) in vectors.iter().zip(labels) {
            if !split || l == lang {
                for (a, b) in total.iter_mut().zip(v) {
                    *a += b
                }
                n += 1;
            }
        }
        total.iter_mut().for_each(|x| *x /= n as f32);
        total
    })
}
