//! Стани охоронних вузлів (ЛР6).

const MAX_ALERT: u8 = 100;
const ALERT_STEP: u8 = 20;
const CRITICAL_VALUE: f64 = 90.0;

/// Вузол завжди рівно в одному з цих станів.
#[derive(Debug, PartialEq)]
pub enum NodeState {
    /// Не веде спостереження.
    Idle,
    /// Веде спостереження; рівень тривоги 0–100.
    Alert(u8),
    /// Заблокований після вторгнення; код інциденту.
    Locked(String),
}

pub struct Calibration {
    pub offset: f64,
}

/// Показник сенсора у відсотках від 0 до 100.
pub struct SensorReading {
    pub value: f64,
    pub ts: u64,
    /// Показник може бути й без даних калібрування.
    pub calibration: Option<Calibration>,
}

pub struct GuardNode {
    pub id: String,
    pub state: NodeState,
    /// Сенсора у вузла може не бути.
    pub sensor: Option<SensorReading>,
}

impl GuardNode {
    /// Підвищує тривогу. Заблокований вузол лишається заблокованим.
    pub fn escalate(&mut self) {
        match &mut self.state {
            NodeState::Idle => self.state = NodeState::Alert(10),
            NodeState::Alert(level) => *level = level.saturating_add(ALERT_STEP).min(MAX_ALERT),
            NodeState::Locked(_) => {}
        }
    }

    /// Блокує вузол із будь-якого стану; для заблокованого оновлює код.
    pub fn lock(&mut self, code: String) {
        match &mut self.state {
            NodeState::Idle | NodeState::Alert(_) => self.state = NodeState::Locked(code),
            NodeState::Locked(old) => *old = code,
        }
    }
}

/// Людський опис поточного стану вузла.
pub fn describe(node: &GuardNode) -> String {
    match &node.state {
        NodeState::Idle => format!("Вузол {} неактивний.", node.id),
        NodeState::Alert(level) => format!("Вузол {} у тривозі, рівень {level}.", node.id),
        NodeState::Locked(code) => format!("Вузол {} заблокований, код {code}.", node.id),
    }
}

/// Опис показника сенсора. Обидва рівні `Option` оброблено без `unwrap()`.
pub fn sensor_summary(node: &GuardNode) -> String {
    // Перший рівень: сенсора може не бути.
    let reading = match &node.sensor {
        Some(reading) => reading,
        None => return "Сенсор не підключений".to_string(),
    };
    // Другий рівень: калібрування може не бути.
    let calib = match &reading.calibration {
        Some(c) => format!(", калібр {:+.1}", c.offset),
        None => String::new(),
    };
    // NaN теж не входить у діапазон.
    let label = if !(0.0..=100.0).contains(&reading.value) {
        "НЕКОРЕКТНО:"
    } else if reading.value > CRITICAL_VALUE {
        "КРИТИЧНО:"
    } else {
        "Показник"
    };
    format!("{label} {:.1} о {}{calib}", reading.value, reading.ts)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn node(state: NodeState) -> GuardNode {
        GuardNode { id: "PX-01".into(), state, sensor: None }
    }

    fn with_sensor(value: f64, calibration: Option<Calibration>) -> GuardNode {
        let sensor = Some(SensorReading { value, ts: 1019, calibration });
        GuardNode { sensor, ..node(NodeState::Idle) }
    }

    #[test]
    fn describe_reports_state() {
        assert_eq!(describe(&node(NodeState::Idle)), "Вузол PX-01 неактивний.");
        assert_eq!(describe(&node(NodeState::Alert(42))), "Вузол PX-01 у тривозі, рівень 42.");
        assert_eq!(
            describe(&node(NodeState::Locked("L-9".into()))),
            "Вузол PX-01 заблокований, код L-9."
        );
    }

    #[test]
    fn escalate_handles_every_state() {
        let cases = [
            (NodeState::Idle, NodeState::Alert(10)),
            (NodeState::Alert(25), NodeState::Alert(45)),
            (NodeState::Alert(90), NodeState::Alert(100)),
            (NodeState::Alert(255), NodeState::Alert(100)), // без переповнення u8
            (NodeState::Locked("L-9".into()), NodeState::Locked("L-9".into())),
        ];
        for (before, after) in cases {
            let mut n = node(before);
            n.escalate();
            assert_eq!(n.state, after);
        }
    }

    #[test]
    fn lock_works_from_every_state() {
        for before in [NodeState::Idle, NodeState::Alert(25), NodeState::Locked("OLD".into())] {
            let mut n = node(before);
            n.lock("0xC1D".into());
            assert_eq!(n.state, NodeState::Locked("0xC1D".into()));
        }
    }

    #[test]
    fn sensor_summary_handles_missing_data() {
        assert_eq!(sensor_summary(&node(NodeState::Idle)), "Сенсор не підключений");
        assert_eq!(sensor_summary(&with_sensor(42.0, None)), "Показник 42.0 о 1019");
        assert_eq!(
            sensor_summary(&with_sensor(42.0, Some(Calibration { offset: -1.5 }))),
            "Показник 42.0 о 1019, калібр -1.5"
        );
    }

    #[test]
    fn sensor_summary_checks_limits() {
        assert_eq!(sensor_summary(&with_sensor(90.0, None)), "Показник 90.0 о 1019");
        assert_eq!(sensor_summary(&with_sensor(90.1, None)), "КРИТИЧНО: 90.1 о 1019");
        for bad in [-0.1, 100.1, f64::NAN, f64::INFINITY] {
            assert!(sensor_summary(&with_sensor(bad, None)).starts_with("НЕКОРЕКТНО:"));
        }
    }
}
