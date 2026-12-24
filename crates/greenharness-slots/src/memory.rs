//! The host's memory pressure, the guard on the automatic floor of 2
//! (ADR-0022): one reading that needs no root and spawns nothing.

/// How short of memory the host is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MemoryPressure {
    Normal,
    Warning,
    /// macOS only: Linux never says it.
    Critical,
}

impl MemoryPressure {
    /// `normal`, `warning` or `critical`.
    pub fn name(self) -> &'static str {
        match self {
            MemoryPressure::Normal => "normal",
            MemoryPressure::Warning => "warning",
            MemoryPressure::Critical => "critical",
        }
    }
}

/// The pressure now, or `None` when this platform has no reading or it cannot
/// be read.
#[cfg(target_os = "macos")]
pub fn memory_pressure() -> Option<MemoryPressure> {
    crate::sysctl_i32("kern.memorystatus_vm_pressure_level").and_then(from_level)
}

/// The pressure now, or `None` when this platform has no reading or it cannot
/// be read.
#[cfg(target_os = "linux")]
pub fn memory_pressure() -> Option<MemoryPressure> {
    std::fs::read_to_string(PSI_FILE)
        .ok()
        .and_then(|text| from_psi(&text))
}

/// The pressure now, or `None` when this platform has no reading or it cannot
/// be read.
#[cfg(not(any(target_os = "macos", target_os = "linux")))]
pub fn memory_pressure() -> Option<MemoryPressure> {
    None
}

#[cfg(target_os = "linux")]
const PSI_FILE: &str = "/proc/pressure/memory";

/// The `some` line's `avg10` from which Linux says `Warning`: some task
/// stalled on memory for a tenth of the last 10 s. Chosen, not measured.
/// holds-until: `waits.jsonl` records memory pressure (the obtuse-zephyr
/// ticket) and shared holds on a Linux host say where stalls begin.
#[cfg(any(target_os = "linux", test))]
const PSI_WARNING_AVG10: f64 = 10.0;

/// `kern.memorystatus_vm_pressure_level`: 1 normal, 2 warning, 4 critical.
#[cfg(any(target_os = "macos", test))]
fn from_level(level: i32) -> Option<MemoryPressure> {
    match level {
        1 => Some(MemoryPressure::Normal),
        2 => Some(MemoryPressure::Warning),
        4 => Some(MemoryPressure::Critical),
        _ => None,
    }
}

/// The text of `/proc/pressure/memory`, judged by its `some` line's `avg10`.
#[cfg(any(target_os = "linux", test))]
fn from_psi(text: &str) -> Option<MemoryPressure> {
    let avg10: f64 = text
        .lines()
        .find_map(|line| line.strip_prefix("some "))?
        .split_whitespace()
        .find_map(|field| field.strip_prefix("avg10="))?
        .parse()
        .ok()
        .filter(|v: &f64| v.is_finite() && *v >= 0.0)?;
    Some(if avg10 >= PSI_WARNING_AVG10 {
        MemoryPressure::Warning
    } else {
        MemoryPressure::Normal
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_macos_level_maps_and_anything_else_is_unreadable() {
        assert_eq!(from_level(1), Some(MemoryPressure::Normal));
        assert_eq!(from_level(2), Some(MemoryPressure::Warning));
        assert_eq!(from_level(4), Some(MemoryPressure::Critical));
        for other in [-1, 0, 3, 5, 8] {
            assert_eq!(from_level(other), None, "{other}");
        }
    }

    fn psi(avg10: &str) -> String {
        format!(
            "some avg10={avg10} avg60=0.00 avg300=0.00 total=1\n\
             full avg10=99.00 avg60=0.00 avg300=0.00 total=1\n"
        )
    }

    #[test]
    fn the_psi_some_line_warns_from_ten() {
        assert_eq!(from_psi(&psi("9.99")), Some(MemoryPressure::Normal));
        assert_eq!(from_psi(&psi("10.00")), Some(MemoryPressure::Warning));
        assert_eq!(from_psi(&psi("55.10")), Some(MemoryPressure::Warning));
    }

    #[test]
    fn garbage_psi_is_unreadable() {
        for text in ["", "garbage", "full avg10=50.00", "some avg10=x", "some "] {
            assert_eq!(from_psi(text), None, "{text:?}");
        }
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn this_mac_reads_its_pressure() {
        assert!(crate::Probe::now().memory.is_some());
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn this_linux_reads_its_pressure_when_the_kernel_offers_it() {
        if std::fs::read_to_string(PSI_FILE).is_ok() {
            assert!(crate::Probe::now().memory.is_some());
        }
    }
}
