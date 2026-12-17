use nc_parser::{Color, StandardColor};
use rust_terminal::terminal::Terminal;

fn text(t: &Terminal) -> Vec<String> {
    (0..t.size().1).map(|r| t.line(r).unwrap().text()).collect()
}

#[test]
fn tui_probes_do_not_leak_text_style_or_move_the_cursor() {
    let probe = b"\x1b_Gi=31337,s=1,v=1,a=q,t=d,f=24;AAAA\x1b\\\x1b[>4;1m\x1b[>1u\x1b[<u";
    for split in 0..=probe.len() {
        let mut t = Terminal::new(8, 2);
        t.write_output(b"shell");
        t.write_output(&probe[..split]);
        t.write_output(&probe[split..]);
        assert_eq!(t.write_output(b"\x1b[6n\x1b[>c"), b"\x1b[1;6R\x1b[>0;1;0c");
        t.write_output(b"\x1b[?1049h\x1b[>4;1m\x1b[38;2;255;255;255m ");
        let style = t.line(0).unwrap().cells[0].style;
        assert!(!style.bold);
        assert_eq!(style.underline_style, nc_parser::UnderlineStyle::None);
        t.write_output(b"\x1b[?1049l");
        assert_eq!(text(&t), ["shell   ", "        "]);
    }
}

#[test]
fn synchronized_frames_still_answer_queries_across_reads() {
    let mut t = Terminal::new(8, 2);
    assert_eq!(t.write_output(b"\x1b[?2026$p"), b"\x1b[?2026;2$y");
    t.write_output(b"\x1b[?2026hpart");
    assert!(t.synchronized());
    assert_eq!(
        t.write_output(b"\x1b[?2026$p\x1b[6n"),
        b"\x1b[?2026;1$y\x1b[1;5R"
    );
    t.write_output(b"ial\x1b[?2026l");
    assert!(!t.synchronized());
    assert_eq!(text(&t)[0], "partial ");
}

#[test]
fn reset_preserves_the_next_incomplete_sequence() {
    let mut t = Terminal::new(6, 2);
    t.write_output(b"dirty\x1b[?25l\x1bc\x1b[38;2;42;");
    t.write_output(b"13;55mZ");
    assert_eq!(text(&t), ["Z     ", "      "]);
    assert_eq!(t.cursor().unwrap().column, 1);
    assert_eq!(
        t.line(0).unwrap().cells[0].style.foreground,
        Some(Color::Rgb(42, 13, 55))
    );
}

#[test]
fn oversized_control_strings_are_discarded_and_history_is_bounded() {
    let mut t = Terminal::new(5, 1);
    t.write_output(b"\x1b]52;c;");
    t.write_output(&[b'a'; 5000]);
    t.write_output(b"\x07ok");
    assert_eq!(text(&t), ["ok   "]);
    for i in 0..2002 {
        t.write_output(format!("\r\n{i:05}").as_bytes());
    }
    t.scroll_view(isize::MAX);
    assert_eq!(text(&t), ["00001"]);
}

#[test]
fn every_split_agrees_including_utf8_and_control_strings() {
    let stream = "ab\x1b[1;31m界e\u{301}\x1b[0m\x1b]0;ignore\x07\r\nxy\x1b[6n".as_bytes();
    let mut expected = Terminal::new(6, 2);
    let answer = expected.write_output(stream);
    assert_eq!(answer, b"\x1b[2;3R");
    assert_eq!(text(&expected), ["ab界e\u{301} ", "xy    "]);
    let line = expected.line(0).unwrap();
    assert_eq!(
        line.cells[2].style.foreground,
        Some(Color::Standard(StandardColor::Red))
    );
    assert!(line.cells[4].style.bold);
    assert_eq!(line.cells[3].width, 0);
    for i in 0..=stream.len() {
        let mut actual = Terminal::new(6, 2);
        let mut replies = actual.write_output(&stream[..i]);
        replies.extend(actual.write_output(&stream[i..]));
        assert_eq!(replies, answer, "split {i}");
        assert_eq!(actual.cursor(), expected.cursor());
        for row in 0..2 {
            assert_eq!(actual.line(row), expected.line(row), "split {i}");
        }
    }
}

#[test]
fn wrap_is_deferred_and_history_stays_anchored() {
    let mut t = Terminal::new(3, 2);
    t.write_output(b"abc\rXYZ123");
    assert_eq!(text(&t), ["XYZ", "123"]);
    t.write_output(b"4");
    assert_eq!(text(&t), ["123", "4  "]);
    t.scroll_view(1);
    assert!(t.cursor().is_none());
    t.write_output(b"567");
    assert_eq!(text(&t), ["XYZ", "123"]);
    t.write_output(b"\x1b[3J");
    assert_eq!(text(&t), ["456", "7  "]);
}

#[test]
fn controls_cursor_limits_and_inclusive_erase() {
    let mut t = Terminal::new(10, 2);
    t.write_output(b"xx\ty\x08Z\n!\x1b[1;2H\x1b[1K");
    assert_eq!(text(&t), ["        Z ", "         !"]);
    t.write_output(b"\x1b[99999;99999H\x1b[J");
    assert_eq!(text(&t), ["        Z ", "          "]);
    t.write_output(b"\x1b[2J\x1b[H\xff\xce");
    t.write_output(b"\xb1");
    assert_eq!(text(&t)[0], "�α        ");
    assert!(t.line(2).is_none());
}

#[test]
fn region_scroll_does_not_overwrite_status_or_primary() {
    let mut t = Terminal::new(4, 3);
    t.write_output(b"main\x1b[?1;1049;2004hstat\r\na\r\nb\x1b[2;3r\x1b[3H\r\nc");
    assert_eq!(text(&t), ["stat", "b   ", "c   "]);
    assert!(t.application_cursor() && t.bracketed_paste());
    t.resize(3, 2);
    t.write_output(b"\x1b[?1049l");
    assert_eq!(text(&t), ["mai", "   "]);
    assert_eq!(t.cursor().unwrap().column, 2);
}

#[test]
fn edits_and_resize_cannot_leave_half_a_wide_glyph() {
    let mut t = Terminal::new(5, 2);
    t.write_output("a界bc\x1b[1;3H\x1b[P".as_bytes());
    assert_eq!(text(&t)[0], "a bc ");
    t.write_output("\r\nab界".as_bytes());
    t.resize(3, 1);
    assert_eq!(text(&t), ["ab "]);
    t.resize(0, 0);
    t.write_output("界".as_bytes());
    assert_eq!(text(&t), ["�"]);
}
