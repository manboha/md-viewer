use std::sync::OnceLock;
use std::time::Instant;

static START: OnceLock<Instant> = OnceLock::new();

/// 프로세스 시작 시각을 기록한다(main 직후 한 번).
pub fn start() {
    let _ = START.set(Instant::now());
}

/// 시작 이후 경과 ms.
pub fn elapsed_ms() -> f64 {
    START
        .get()
        .map(|s| s.elapsed().as_secs_f64() * 1000.0)
        .unwrap_or(0.0)
}

/// `[timing] 단계: N.N ms` 한 줄을 stderr에 남긴다.
pub fn mark(stage: &str) {
    eprintln!("[timing] {stage}: {:.1} ms", elapsed_ms());
}
