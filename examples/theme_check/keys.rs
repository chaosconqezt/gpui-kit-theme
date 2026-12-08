//! Normalize platform key names without depending on a GUI runtime.

pub fn normalize_key(key: &str) -> String {
    let name = match key {
        " " => "space".to_owned(),
        "\t" => "tab".to_owned(),
        "\r" | "\n" | "\r\n" => "enter".to_owned(),
        _ => key.trim().to_lowercase(),
    };
    match name.as_str() {
        "esc" => "escape".into(),
        "return" => "enter".into(),
        "ins" => "insert".into(),
        "page_up" => "pageup".into(),
        "page_down" => "pagedown".into(),
        "arrowup" => "up".into(),
        "arrowdown" => "down".into(),
        "arrowleft" => "left".into(),
        "arrowright" => "right".into(),
        _ => name,
    }
}

#[cfg(test)]
mod tests {
    use super::normalize_key;

    #[test]
    fn space_tab_and_return_are_not_lost_to_trimming() {
        for (raw, expected) in [
            (" ", "space"),
            ("Space", "space"),
            ("\t", "tab"),
            ("\n", "enter"),
            ("\r", "enter"),
            ("\r\n", "enter"),
            ("Return", "enter"),
        ] {
            assert_eq!(normalize_key(raw), expected);
        }
    }

    #[test]
    fn aliases_and_letter_case_are_normalized() {
        for (raw, expected) in [
            (" Esc ", "escape"),
            ("Ins", "insert"),
            ("Page_Up", "pageup"),
            ("Page_Down", "pagedown"),
            ("ArrowUp", "up"),
            ("ArrowDown", "down"),
            ("ArrowLeft", "left"),
            ("ArrowRight", "right"),
            (" F5 ", "f5"),
            ("Ы", "ы"),
            ("\\", "\\"),
        ] {
            assert_eq!(normalize_key(raw), expected);
        }
    }
}
