use rstat::style::Code;

#[test]
fn each_color_of_the_palette_prints_the_bytes_of_xterm_256color() {
    let expected = [
        (0, "\x1b[30m"),
        (7, "\x1b[37m"),
        (8, "\x1b[90m"),
        (15, "\x1b[97m"),
        (16, "\x1b[38;5;16m"),
        (214, "\x1b[38;5;214m"),
        (255, "\x1b[38;5;255m"),
    ];
    for (n, bytes) in expected {
        assert_eq!(Code::Color(n).to_string(), bytes, "color {n}");
    }
}
