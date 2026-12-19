//! Shared helpers for turning low-level failures into messages a user can act on.
//!
//! Every error that reaches the UI is written in German, says what went wrong in
//! plain words and, where possible, what to do next. Raw tool output is reduced
//! to one short "Details" line so the banner stays readable.

use std::io;

/// Longest detail line shown to the user; the full text belongs in the log.
const DETAIL_MAX_CHARS: usize = 220;

/// Describes an I/O error in plain German (without the file name).
pub fn describe_io_error(err: &io::Error) -> String {
    match err.kind() {
        io::ErrorKind::NotFound => "die Datei oder der Ordner existiert nicht (mehr)".to_string(),
        io::ErrorKind::PermissionDenied => {
            "keine Berechtigung – bitte Zugriffsrechte prüfen".to_string()
        }
        io::ErrorKind::StorageFull => "der Speicherplatz ist voll".to_string(),
        io::ErrorKind::AlreadyExists => "die Datei existiert bereits".to_string(),
        io::ErrorKind::ReadOnlyFilesystem => "das Laufwerk ist schreibgeschützt".to_string(),
        io::ErrorKind::TimedOut => "der Zugriff hat zu lange gedauert".to_string(),
        _ => format!("Systemmeldung: {err}"),
    }
}

/// Picks the most telling line of tool output (the last `ERROR:` line or the
/// last non-empty line) and shortens it for display.
pub fn detail_line(output: &str) -> Option<String> {
    let lines: Vec<&str> = output
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect();
    let pick = lines
        .iter()
        .rev()
        .find(|l| l.starts_with("ERROR:") || l.starts_with("error:"))
        .or_else(|| lines.last())?;
    Some(shorten(pick, DETAIL_MAX_CHARS))
}

/// Appends a technical detail in parentheses, if there is one.
pub fn with_detail(message: &str, detail: Option<&str>) -> String {
    match detail.map(str::trim).filter(|d| !d.is_empty()) {
        Some(d) => format!("{message} (Details: {d})"),
        None => message.to_string(),
    }
}

/// Cuts `text` to at most `max` characters, ending with an ellipsis if shortened.
pub fn shorten(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        return text.to_string();
    }
    let cut: String = text.chars().take(max.saturating_sub(1)).collect();
    format!("{}…", cut.trim_end())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn io_errors_read_as_plain_german() {
        let e = io::Error::from(io::ErrorKind::NotFound);
        assert_eq!(
            describe_io_error(&e),
            "die Datei oder der Ordner existiert nicht (mehr)"
        );
        let e = io::Error::from(io::ErrorKind::PermissionDenied);
        assert!(describe_io_error(&e).contains("Berechtigung"));
    }

    #[test]
    fn detail_prefers_the_last_error_line() {
        let out =
            "[youtube] abc: Downloading\nERROR: [youtube] abc: Video unavailable\nWARNING: x\n";
        assert_eq!(
            detail_line(out).as_deref(),
            Some("ERROR: [youtube] abc: Video unavailable")
        );
    }

    #[test]
    fn detail_falls_back_to_the_last_line_and_ignores_blank_output() {
        assert_eq!(
            detail_line("a\n\nValueError: bad\n\n").as_deref(),
            Some("ValueError: bad")
        );
        assert_eq!(detail_line("  \n \n"), None);
    }

    #[test]
    fn long_details_are_shortened() {
        let long = "x".repeat(500);
        let d = detail_line(&long).unwrap_or_default();
        assert_eq!(d.chars().count(), DETAIL_MAX_CHARS);
        assert!(d.ends_with('…'));
    }

    #[test]
    fn with_detail_skips_empty_details() {
        assert_eq!(with_detail("Fehler.", None), "Fehler.");
        assert_eq!(with_detail("Fehler.", Some("  ")), "Fehler.");
        assert_eq!(
            with_detail("Fehler.", Some("abc")),
            "Fehler. (Details: abc)"
        );
    }
}
