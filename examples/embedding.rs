#[cfg(feature = "local-search")]
#[path = "support/embedding.rs"]
mod experiment;

#[cfg(feature = "local-search")]
fn main() {
    experiment::run();
}

#[cfg(not(feature = "local-search"))]
fn main() {
    panic!("build with --features local-search");
}
