use super::*;

pub(super) struct Measure;

impl Measure {
    pub(super) fn run(label: &str, iterations: usize, mut operation: impl FnMut()) {
        operation();
        let start = Instant::now();
        for _ in 0..iterations {
            operation();
        }
        let elapsed = start.elapsed();
        let per_iteration = elapsed.as_secs_f64() * 1000.0 / iterations as f64;
        println!("{label}: {per_iteration:.3} ms/iteration ({iterations} iterations)");
    }
}
