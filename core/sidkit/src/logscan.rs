//! Читання чужих логів (ЛР5).

/// Декодує фрагмент і залишає поруч оригінал.
pub fn decode_fragment(log: String) -> String {
    let decoded = process(&log);
    format!("{} / оригінал: {}", decoded, log)
}

// Лише читає рядок, тому позичає його, а не забирає у володіння.
fn process(s: &str) -> String {
    s.to_uppercase()
}

/// Повертає довшу з двох координат; якщо довжини рівні, то першу.
/// `'a` каже компілятору, що результат може посилатися на будь-який із входів.
pub fn pick_longer_coordinate<'a>(a: &'a str, b: &'a str) -> &'a str {
    if a.len() >= b.len() {
        a
    } else {
        b
    }
}

/// Декодує всі фрагменти, лише позичаючи їх.
pub fn decode_all(fragments: &[String]) -> Vec<String> {
    fragments.iter().map(|f| process(f)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    /// Версія до рефакторингу. Потрібна лише для порівняння.
    #[allow(clippy::all)]
    fn decode_all_before(fragments: Vec<String>) -> Vec<String> {
        let mut result = Vec::new();
        for f in fragments.clone() {
            let up = f.clone().to_uppercase();
            result.push(up.clone());
        }
        result
    }

    fn log_lines(count: usize) -> Vec<String> {
        (0..count)
            .map(|i| format!("2026-12-30 node-{i} sector-a2-fox status=ok"))
            .collect()
    }

    fn median(mut times: Vec<Duration>) -> Duration {
        times.sort();
        times[times.len() / 2]
    }

    #[test]
    fn decode_fragment_smoke() {
        assert_eq!(
            decode_fragment(String::from("b7-coords")),
            "B7-COORDS / оригінал: b7-coords"
        );
    }

    #[test]
    fn picks_the_longer_one() {
        assert_eq!(pick_longer_coordinate("50.45N", "30.5234E"), "30.5234E");
        assert_eq!(pick_longer_coordinate("30.5234E", "50.45N"), "30.5234E");
        assert_eq!(pick_longer_coordinate("a1", "b2"), "a1");
    }

    #[test]
    fn decode_all_keeps_old_behaviour() {
        let logs = log_lines(100);
        assert_eq!(decode_all(&logs), decode_all_before(logs));
        assert!(decode_all(&[]).is_empty());
    }

    /// Запуск: cargo test --release measure -- --ignored --nocapture
    #[test]
    #[ignore = "мікробенчмарк, запускати окремо в release"]
    fn measure_decode_all() {
        let logs = log_lines(50_000);
        let (mut before, mut after) = (Vec::new(), Vec::new());
        for _ in 0..51 {
            let input = logs.clone(); // копія для старої версії, поза виміром
            let t = Instant::now();
            let old = decode_all_before(input);
            before.push(t.elapsed());

            let t = Instant::now();
            let new = decode_all(&logs);
            after.push(t.elapsed());
            assert_eq!(old, new);
        }
        let (before, after) = (median(before), median(after));
        println!("рядків: {}, запусків: 51, медіана", logs.len());
        println!("до:    {before:?}");
        println!("після: {after:?}");
        println!("швидше у {:.1} раза", before.as_secs_f64() / after.as_secs_f64());
    }
}
