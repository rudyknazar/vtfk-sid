pub mod guard;
pub mod intel;
pub mod logscan;

use sha2::{Digest, Sha256};

// Сід за варіантом (N % 4): 0 - alpha, 1 - beta, 2 - gamma, 3 - delta.
const SEED: &str = "techno-b7-beta";

/// Джерело вхідних даних: логіка не знає, справжнє воно чи мок.
trait DataSource {
    fn fetch(&self) -> String;
}

/// Справжнє джерело: файл із сідом у томі з ЛР3.
/// Якщо файл не читається, повертає порожній рядок.
struct VolumeSource {
    path: String,
}

impl DataSource for VolumeSource {
    fn fetch(&self) -> String {
        std::fs::read_to_string(&self.path).unwrap_or_default()
    }
}

/// SHA-256 від сіда: 32 байти, тобто 64 hex-символи.
fn generate_key(seed: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(seed.as_bytes());
    let digest = hasher.finalize();
    digest.iter().map(|b| format!("{b:02x}")).collect()
}

/// Порожня відповідь джерела означає "ключа немає", тому повертаємо порожній
/// рядок: хеш порожнього рядка виглядав би як справжній ключ.
fn generate_key_from_source(source: &dyn DataSource) -> String {
    let data = source.fetch();
    let seed = data.trim();
    if seed.is_empty() {
        return String::new();
    }
    generate_key(seed)
}

/// Демонстрація читання логів: `cargo run -- logs`.
fn show_logs() {
    let fragments = ["sector-a2-fox", "sector-b7-level-minus3"].map(String::from);
    for line in logscan::decode_all(&fragments) {
        println!("{line}");
    }
    let longer = logscan::pick_longer_coordinate(&fragments[0], &fragments[1]);
    println!("{}", logscan::decode_fragment(longer.to_string()));
}

/// Демонстрація станів охоронного вузла: `cargo run -- guard`.
fn show_guard() {
    use guard::{Calibration, GuardNode, NodeState, SensorReading};

    let mut node = GuardNode {
        id: "PX-01".into(),
        state: NodeState::Alert(25), // варіант 1
        sensor: None,
    };
    println!("{} {}", guard::describe(&node), guard::sensor_summary(&node));
    node.escalate();
    println!("{}", guard::describe(&node));
    node.lock("0xC1D".into());
    node.escalate(); // заблокований вузол не змінюється
    let calibration = Some(Calibration { offset: 0.5 });
    node.sensor = Some(SensorReading { value: 95.0, ts: 1019, calibration });
    println!("{} {}", guard::describe(&node), guard::sensor_summary(&node));
}

/// Демонстрація стійкого читання: `cargo run -- intel`.
fn show_intel() {
    let paths = [
        "fixtures/missing_log.txt",
        "fixtures/corrupted_log.bin",
        "fixtures/variant1.bin",
        "fixtures/clean_log.txt",
    ];
    for path in paths {
        match intel::decode_log(path) {
            Ok(lines) => println!("{path}: {}", lines.join(" | ")),
            Err(e) => println!("{path}: {e}"),
        }
    }
    let ok = intel::process_all(&paths, "incidents.log");
    println!("Прочитано {ok} з {}, збої записано в incidents.log", paths.len());
}

fn main() {
    match std::env::args().nth(1).as_deref() {
        Some("logs") => return show_logs(),
        Some("guard") => return show_guard(),
        Some("intel") => return show_intel(),
        _ => {}
    }

    // SID_SEED_PATH - звідки читати сід; якщо не задано, беремо сід варіанта.
    let key = match std::env::var("SID_SEED_PATH") {
        Ok(path) => generate_key_from_source(&VolumeSource { path }),
        Err(_) => generate_key(SEED),
    };
    if key.is_empty() {
        eprintln!("Джерело не повернуло сід, ключ не створено");
        std::process::exit(1);
    }
    println!("Ключ відмички: {key}");

    // SID_KEY_PATH - куди записати ключ, наприклад /data/sid.key у томі з ЛР3.
    if let Ok(path) = std::env::var("SID_KEY_PATH") {
        if let Err(e) = std::fs::write(&path, &key) {
            eprintln!("Не вдалося записати ключ у {path}: {e}");
            std::process::exit(1);
        }
        println!("Ключ записано у {path}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Мок: повертає задану відповідь без мережі та диска.
    struct MockSource {
        response: &'static str,
    }

    impl DataSource for MockSource {
        fn fetch(&self) -> String {
            self.response.to_string()
        }
    }

    #[test]
    fn generate_key_is_deterministic() {
        let key = generate_key(SEED);
        assert_eq!(key, generate_key(SEED));
        assert_eq!(key.len(), 64);
    }

    #[test]
    fn generate_key_differs_for_different_seed() {
        assert_ne!(generate_key("alpha"), generate_key("beta"));
    }

    #[test]
    fn generate_key_matches_known_sha256() {
        // Еталонне значення SHA-256("abc") зі стандарту FIPS 180.
        assert_eq!(
            generate_key("abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn generate_key_from_source_uses_mock_not_real_server() {
        let mock = MockSource { response: "mock-seed-0xC1D" };
        assert_eq!(generate_key_from_source(&mock), generate_key("mock-seed-0xC1D"));
    }

    #[test]
    fn generate_key_from_source_returns_no_key_for_empty_response() {
        let empty = MockSource { response: "" };
        let blank = MockSource { response: " \n" };
        assert_eq!(generate_key_from_source(&empty), "");
        assert_eq!(generate_key_from_source(&blank), "");
    }
}
