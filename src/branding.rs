use std::fmt::Write;

// Solid block wordmark. Each row is indented a little more than the one above
// it, which gives the mark its italic slant even in fonts without an oblique face.
const ART: [&str; 7] = [
    "       █████  ███████          █████  ██   ██ ███████ ██      ██",
    "     ██   ██   ███           ██   ██ ██   ██ ██      ██      ██",
    "    ██   ██   ███   ███████ ██      ██   ██ ██      ██      ██",
    "   ██   ██   ███   ███████  █████  ███████ ██████  ██      ██",
    "  ██   ██   ███                ██ ██   ██ ██      ██      ██",
    "  █████    ███           ██   ██ ██   ██ ██      ██      ██",
    "     ██    ███            █████  ██   ██ ███████ ███████ ███████",
];
const ART_WIDTH: usize = 64;
const ORANGE: &str = "\x1b[1;3;38;2;255;138;0m";
const AMBER: &str = "\x1b[3;38;2;255;178;102m";
const RESET: &str = "\x1b[0m";

/// The launch banner for the first shell. Returns no bytes for panes too narrow
/// to hold the wordmark; `-e` launches never call this.
pub fn banner(columns: usize) -> Vec<u8> {
    if columns < 24 {
        return Vec::new();
    }
    let mut out = String::from("\r\n");
    if columns >= ART_WIDTH + 4 {
        let margin = " ".repeat((columns - ART_WIDTH) / 2);
        for line in ART {
            let _ = writeln!(out, "{margin}{ORANGE}{line}{RESET}\r");
        }
        let tagline = format!("native terminal emulator · v{}", env!("CARGO_PKG_VERSION"));
        let pad = " ".repeat(ART_WIDTH.saturating_sub(tagline.chars().count()) / 2);
        let _ = writeln!(out, "{margin}{pad}{AMBER}{tagline}{RESET}\r");
    } else {
        let _ = writeln!(out, "  {ORANGE}QT-shell{RESET}\r");
        let _ = writeln!(
            out,
            "  {AMBER}native terminal emulator · v{}{RESET}\r",
            env!("CARGO_PKG_VERSION")
        );
    }
    out.push_str("\r\n");
    out.into_bytes()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn banner_fits_the_requested_width_and_always_resets() {
        let wide = String::from_utf8(banner(80)).unwrap();
        assert!(wide.contains("QT-shell") || wide.contains("█████"));
        assert!(wide.contains(ORANGE));
        assert!(wide.ends_with(&format!("{RESET}\r\n\r\n")));
        assert!(wide.lines().all(|line| {
            let plain = line
                .replace(ORANGE, "")
                .replace(AMBER, "")
                .replace(RESET, "")
                .replace('\r', "");
            plain.chars().count() <= 80
        }));
        let narrow = String::from_utf8(banner(40)).unwrap();
        assert!(narrow.contains("QT-shell"));
        assert!(banner(20).is_empty());
    }
}
