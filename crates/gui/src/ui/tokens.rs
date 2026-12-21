//! The sizes of the app. Rust reads the constants, and `css` gives the same
//! values to the stylesheet as variables: `space::S` is `--space-s`.

/// Defines constants and the CSS variables holding the same values.
macro_rules! scale {
    ($(#[$doc:meta])* $module:ident: $($name:ident = $value:literal),+ $(,)?) => {
        $(#[$doc])*
        pub mod $module {
            $(pub const $name: i32 = $value;)+
            pub(super) const ALL: &[(&str, i32)] = &[$((stringify!($name), $value)),+];
        }
    };
}

scale! {
    /// Gaps, margins and padding.
    space: XXS = 2, XS = 6, S = 12, M = 18, L = 24, XL = 36, XXL = 48,
}

scale! {
    /// Icon sizes. Symbolic icons are drawn on a 16 px grid: only its
    /// multiples keep their edges sharp.
    icon: SYMBOL = 16, SMALL = 24, ROW = 32, TILE = 64, BANNER = 96, HERO = 128, ART = 192,
}

/// The widest a page's column gets.
pub mod width {
    /// Reading and lists.
    pub const PAGE: i32 = 860;
    /// Grids of tiles.
    pub const TILES: i32 = 1000;
}

/// The tokens as CSS variables, to load before the stylesheet.
pub fn css() -> String {
    let mut out = String::from(":root {\n");
    for (group, values) in [("space", space::ALL), ("icon", icon::ALL)] {
        for (name, value) in values {
            out.push_str(&format!(
                "\t--{group}-{}: {value}px;\n",
                name.to_lowercase()
            ));
        }
    }
    out.push_str("}\n");
    out
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    fn sources(dir: &Path, out: &mut Vec<PathBuf>) {
        for entry in std::fs::read_dir(dir).unwrap().flatten() {
            let path = entry.path();
            if path.is_dir() {
                sources(&path, out);
            } else if path.extension().is_some_and(|x| x == "rs") {
                out.push(path);
            }
        }
    }

    /// The number set by `property` in `line`, but for 0.
    fn raw_number(line: &str, property: &str) -> bool {
        line.split(property).skip(1).any(|rest| {
            let value = rest.trim_start_matches(|c: char| !c.is_ascii_digit() && c != ',');
            let digits: String = value.chars().take_while(char::is_ascii_digit).collect();
            let direct = rest.len() - value.len() <= 2;
            direct && digits.parse::<i32>().is_ok_and(|n| n != 0)
        })
    }

    /// GTK ignores an unknown variable without a word.
    #[test]
    fn tokens_reach_the_stylesheet() {
        let css = super::css();
        assert!(css.contains("--space-s: 12px;"));
        let sheet = include_str!("../../data/style.css");
        for used in sheet.split("var(--").skip(1) {
            let name = used.split([')', ',']).next().unwrap();
            assert!(
                css.contains(&format!("--{name}:")) || sheet.contains(&format!("--{name}:")),
                "unknown variable --{name}"
            );
        }
    }

    #[test]
    fn views_take_their_sizes_from_the_tokens() {
        let mut files = Vec::new();
        sources(
            &Path::new(env!("CARGO_MANIFEST_DIR")).join("src"),
            &mut files,
        );
        let mut found = Vec::new();
        for file in files.iter().filter(|f| !f.ends_with("ui/tokens.rs")) {
            for (i, line) in std::fs::read_to_string(file).unwrap().lines().enumerate() {
                let raw = [
                    "margin_top",
                    "margin_bottom",
                    "margin_start",
                    "margin_end",
                    "spacing",
                    "pixel_size",
                    "Orientation::Vertical,",
                    "Orientation::Horizontal,",
                ]
                .iter()
                .any(|p| raw_number(line, p));
                if raw && !line.contains("assert") {
                    found.push(format!("{}:{}: {}", file.display(), i + 1, line.trim()));
                }
            }
        }
        assert!(
            found.is_empty(),
            "use ui::space or ui::icon:\n{}",
            found.join("\n")
        );
    }

    #[test]
    fn corners_come_from_the_tokens() {
        let sheet = include_str!("../../data/style.css");
        let raw: Vec<&str> = sheet
            .lines()
            .filter(|l| l.contains("radius:") && !l.contains("var(--radius-"))
            .filter(|l| !l.trim_end().ends_with("radius: 0;"))
            .collect();
        assert!(raw.is_empty(), "use a --radius variable: {raw:?}");
    }
}
