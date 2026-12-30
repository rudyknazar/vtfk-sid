//! Стійке читання журналів, що не падає на битих файлах (ЛР7).

use crate::logscan;
use std::fmt;
use std::io::{self, Write};

#[derive(Debug, PartialEq)]
pub enum ReadLogError {
    /// Файлу за цим шляхом немає.
    NotFound(String),
    /// Немає права читати файл.
    PermissionDenied,
    /// Вміст не UTF-8; `offset` — позиція першого поганого байта.
    Corrupted { offset: usize },
    /// Інший збій читання, наприклад шлях веде до теки.
    Other(String),
}

impl fmt::Display for ReadLogError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            ReadLogError::NotFound(path) => write!(f, "файл {path} не знайдено"),
            ReadLogError::PermissionDenied => write!(f, "немає права читати файл"),
            ReadLogError::Corrupted { offset } => write!(f, "не UTF-8, збій на байті {offset}"),
            ReadLogError::Other(reason) => write!(f, "збій читання: {reason}"),
        }
    }
}

impl std::error::Error for ReadLogError {}

// Не `impl From`, бо `io::Error` не знає шляху до файлу.
fn classify_io_error(path: &str, e: io::Error) -> ReadLogError {
    match e.kind() {
        io::ErrorKind::NotFound => ReadLogError::NotFound(path.to_string()),
        io::ErrorKind::PermissionDenied => ReadLogError::PermissionDenied,
        _ => ReadLogError::Other(e.to_string()),
    }
}

/// Читає журнал як UTF-8 рядок.
pub fn read_log(path: &str) -> Result<String, ReadLogError> {
    let bytes = std::fs::read(path).map_err(|e| classify_io_error(path, e))?;
    let text = String::from_utf8(bytes).map_err(|e| ReadLogError::Corrupted {
        offset: e.utf8_error().valid_up_to(),
    })?;
    Ok(text)
}

/// Читає журнал і декодує його рядки через `logscan`.
pub fn decode_log(path: &str) -> Result<Vec<String>, ReadLogError> {
    let text = read_log(path)?;
    let lines: Vec<String> = text.lines().map(String::from).collect();
    Ok(logscan::decode_all(&lines))
}

/// Як `read_log`, але збій ще й дописує рядком у `log_path`.
pub fn read_log_logged(path: &str, log_path: &str) -> Result<String, ReadLogError> {
    let result = read_log(path);
    if let Err(err) = &result {
        // Журнал допоміжний: якщо він недоступний, читання файлів триває.
        let _ = append_incident(log_path, path, err);
    }
    result
}

fn append_incident(log_path: &str, path: &str, err: &ReadLogError) -> io::Result<()> {
    let mut file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(log_path)?;
    writeln!(file, "{path}: {err:?}")
}

/// Обробляє всі файли й повертає кількість прочитаних.
/// Тут немає `?`: один битий файл не має зупиняти решту.
pub fn process_all(paths: &[&str], log_path: &str) -> usize {
    paths
        .iter()
        .filter(|path| read_log_logged(path, log_path).is_ok())
        .count()
}

#[cfg(test)]
mod tests {
    use super::*;

    const CLEAN: &str = "fixtures/clean_log.txt";
    const MISSING: &str = "fixtures/missing_log.txt";
    const CORRUPTED: &str = "fixtures/corrupted_log.bin";
    const VARIANT: &str = "fixtures/variant1.bin";

    #[test]
    fn read_log_keeps_level1_behaviour() {
        assert!(read_log(CLEAN).unwrap().contains("SID 2.14 boot ok"));
        assert_eq!(read_log(MISSING), Err(ReadLogError::NotFound(MISSING.into())));
        assert_eq!(read_log(CORRUPTED), Err(ReadLogError::Corrupted { offset: 4 }));
    }

    #[test]
    fn variant_fixture_breaks_after_first_byte() {
        assert_eq!(read_log(VARIANT), Err(ReadLogError::Corrupted { offset: 1 }));
    }

    #[test]
    fn io_errors_are_classified() {
        let classify = |kind: io::ErrorKind| classify_io_error("a.log", kind.into());
        assert_eq!(classify(io::ErrorKind::NotFound), ReadLogError::NotFound("a.log".into()));
        assert_eq!(classify(io::ErrorKind::PermissionDenied), ReadLogError::PermissionDenied);
        assert!(matches!(classify(io::ErrorKind::TimedOut), ReadLogError::Other(_)));
    }

    #[test]
    fn decode_log_uses_logscan() {
        assert_eq!(decode_log(CLEAN).unwrap(), ["SID 2.14 BOOT OK", "PERIMETER: STABLE"]);
        assert!(decode_log(MISSING).is_err());
    }

    #[test]
    fn process_all_logs_each_failure_and_continues() {
        let log = std::env::temp_dir().join(format!("sidkit-{}.log", std::process::id()));
        let log = log.to_str().unwrap();
        let _ = std::fs::remove_file(log);

        // Чистий файл останній: до нього треба дійти повз усі збої.
        assert_eq!(process_all(&[MISSING, CORRUPTED, VARIANT, CLEAN], log), 1);
        let text = std::fs::read_to_string(log).unwrap();
        std::fs::remove_file(log).unwrap();

        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines.len(), 3);
        assert!(lines[0].starts_with(MISSING) && lines[0].contains("NotFound"));
        assert!(lines[1].starts_with(CORRUPTED) && lines[1].contains("offset: 4"));
        assert!(lines[2].starts_with(VARIANT) && lines[2].contains("offset: 1"));
    }

    #[test]
    fn unavailable_incident_log_does_not_stop_processing() {
        assert_eq!(process_all(&[MISSING, CLEAN], "no-such-dir/incidents.log"), 1);
    }
}
