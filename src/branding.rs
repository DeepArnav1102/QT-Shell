use std::fmt::Write;

// Half blocks round the corners without relying on the installed font.
const ART: [&str; 5] = [
    "▄██████▄  ████████       ▄██████▄  ██    ██  ███████  ██      ██",
    "██    ██     ██          ██    ▀▀  ██    ██  ██       ██      ██",
    "██    ██     ██   █████  ▀██████▄  ████████  ██████   ██      ██",
    "██  ▀███     ██          ▄▄    ██  ██    ██  ██       ██      ██",
    "▀█████▀██    ██          ▀██████▀  ██    ██  ███████  ██████  ██████",
];
const ROW_COLORS: [&str; ART.len()] = [
    "\x1b[38;2;255;178;71m",
    "\x1b[38;2;255;156;43m",
    "\x1b[38;2;255;134;19m",
    "\x1b[38;2;255;112;8m",
    "\x1b[38;2;255;90;0m",
];
const VERSION: &str = concat!("v", env!("CARGO_PKG_VERSION"));
const AMBER: &str = "\x1b[38;2;255;178;102m";
const RESET: &str = "\x1b[0m";

/// The launch banner for the first shell. Returns no bytes for panes too narrow
/// to hold the wordmark; `-e` launches never call this.
pub fn banner(columns: usize) -> Vec<u8> {
    if columns < 24 {
        return Vec::new();
    }
    let mut out = String::from("\r\n");
    let width = ART.iter().map(|line| line.chars().count()).max().unwrap();
    if columns >= width {
        let margin = " ".repeat((columns - width) / 2);
        for (line, color) in ART.iter().zip(ROW_COLORS) {
            let _ = writeln!(out, "{margin}{color}{line}\r");
        }
        let tagline = format!("────  NATIVE TERMINAL  ·  {VERSION}  ────");
        let _ = writeln!(out, "{AMBER}{tagline:^columns$}{RESET}\r");
    } else {
        let _ = writeln!(
            out,
            "  {}QT-shell  {AMBER}{VERSION}{RESET}\r",
            ROW_COLORS[2]
        );
    }
    out.push_str("\r\n");
    out.into_bytes()
}

#[cfg(test)]
mod tests {
    use super::*;
    use qt_shell::terminal::Terminal;

    #[test]
    fn banner_is_upright_and_leaves_a_clean_prompt() {
        for columns in [24, 40, 67, 68, 80] {
            let mut terminal = Terminal::new(columns, 24);
            terminal.write_output(&banner(columns));
            let cursor = terminal.cursor().unwrap();
            let first = terminal.line(1).unwrap().text();
            assert!(first.contains(if columns >= 68 {
                "████"
            } else {
                "QT-shell"
            }));
            for row in 0..cursor.row {
                let line = terminal.line(row).unwrap();
                assert!(!line.wrapped);
                assert!(line.cells.iter().all(|cell| !cell.style.italic));
            }
            assert_eq!(cursor.column, 0);
            assert_eq!(cursor.style, Default::default());
        }
        assert!(banner(20).is_empty());
    }
}
