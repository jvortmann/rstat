use rstat::style::{Code, Style, Symbols};

/// The glyphs outside ASCII that take one cell both in zsh and in the terminal. A scratch
/// Herdr core (ghostty 1.3.2-dev) measured them against zsh on 2026-12-06, and `↑ ↓ Ϟ` show
/// in the zsh prompt since `gitstatus.zsh`. U+2630 `☰` takes two cells in Herdr and one in
/// zsh, which breaks the zsh line editor. Measure a new glyph in both before it joins the list.
/// The three icons of a Nerd Font are U+EBD2 `nf-cod-layers`, U+F418 `nf-oct-git_branch` and
/// U+F407 `nf-oct-git_pull_request`.
const ONE_CELL: [char; 12] = [
    '↑', '↓', 'Ϟ', '•', '⧓', '◎', '→', '⧉', '⑂', '\u{ebd2}', '\u{f418}', '\u{f407}',
];

#[test]
fn each_glyph_of_a_style_takes_one_cell_in_zsh_and_in_the_terminal() {
    for (name, style) in [
        ("default", Style::default()),
        ("Nerd Font", Style::nerd_font()),
    ] {
        for glyph in text_of(&style).iter().flat_map(|text| text.chars()) {
            assert!(
                glyph.is_ascii_graphic() || glyph == ' ' || ONE_CELL.contains(&glyph),
                "the {name} style has {glyph:?} (U+{:04X}), which is not in the list of \
                 glyphs that take one cell",
                u32::from(glyph)
            );
        }
    }
}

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

/// Each text of `style` that the prompt line can print. The patterns name each field, so a
/// new field of `Style` or `Symbols` does not build until it joins this list or the paints.
fn text_of(style: &Style) -> Vec<&str> {
    let Style {
        reset: _,
        branch: _,
        detached: _,
        ahead: _,
        behind: _,
        conflict: _,
        deleted: _,
        untracked: _,
        changed: _,
        staged: _,
        gitbutler: _,
        target: _,
        fast_forward: _,
        not_in_target: _,
        stacks: _,
        lanes: _,
        pull_requests: _,
        unpushed: _,
        symbols,
        open,
        close,
        separator,
    } = style;
    let Symbols {
        ahead,
        behind,
        conflict,
        deleted,
        untracked,
        changed,
        staged,
        gitbutler,
        target,
        fast_forward,
        not_in_target,
        stacks,
        lanes,
        pull_requests,
        unpushed,
    } = symbols;
    vec![
        ahead,
        behind,
        conflict,
        deleted,
        untracked,
        changed,
        staged,
        gitbutler,
        target,
        fast_forward,
        not_in_target,
        stacks,
        lanes,
        pull_requests,
        unpushed,
        open,
        close,
        separator,
    ]
}
