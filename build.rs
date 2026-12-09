//! Discover additional bundled theme pairs at build time.
use std::{env, fs, path::PathBuf};

fn main() {
    let root = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").unwrap());
    let dir = root.join("themes").join("extra");
    println!("cargo:rerun-if-changed={}", dir.display());
    let mut dirs: Vec<_> = match fs::read_dir(&dir) {
        Ok(entries) => entries
            .map(|entry| entry.expect("read theme directory").path())
            .filter(|path| path.is_dir())
            .collect(),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Vec::new(),
        Err(error) => panic!("cannot read {}: {error}", dir.display()),
    };
    dirs.sort();
    let mut themes = Vec::new();
    for path in dirs {
        let id = path
            .file_name()
            .and_then(|v| v.to_str())
            .expect("theme directory name must be UTF-8")
            .to_string();
        assert!(
            !id.is_empty()
                && id
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_'),
            "theme id must use lowercase ASCII letters, digits and underscores: {id}"
        );
        assert!(
            !["light", "dark", "system", "gray", "unknown"].contains(&id.as_str()),
            "reserved theme id: {id}"
        );
        let title_file = path.join("title.txt");
        let dark = path.join("dark.json");
        let light = path.join("light.json");
        for file in [&title_file, &dark, &light] {
            println!("cargo:rerun-if-changed={}", file.display());
            assert!(file.is_file(), "theme {id} is missing {}", file.display());
        }
        let title = fs::read_to_string(&title_file)
            .expect("read theme title")
            .trim()
            .to_string();
        assert!(!title.is_empty(), "theme {id} has an empty title");
        themes.push((id, title, dark, light));
    }
    let mut code = String::from(
        "#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]\n#[serde(rename_all = \"snake_case\")]\n#[non_exhaustive]\npub enum ThemePreference { Light, Dark, #[default] System, Gray,\n",
    );
    for (i, (id, _, _, _)) in themes.iter().enumerate() {
        code.push_str(&format!("#[serde(rename = {id:?})] Extra{i},\n"));
    }
    code.push_str("#[serde(other)] Unknown }\n");
    code.push_str("const PREFERENCE_ALL: &[ThemePreference] = &[ThemePreference::Light, ThemePreference::Dark, ThemePreference::System, ThemePreference::Gray,");
    for i in 0..themes.len() {
        code.push_str(&format!("ThemePreference::Extra{i},"));
    }
    code.push_str(
        "];\nimpl ThemePreference {\nfn extra_id(self) -> Option<&'static str> { match self {\n",
    );
    for (i, (id, _, _, _)) in themes.iter().enumerate() {
        code.push_str(&format!("Self::Extra{i} => Some({id:?}),\n"));
    }
    code.push_str("_ => None } }\nfn extra_title(self) -> Option<&'static str> { match self {\n");
    for (i, (_, title, _, _)) in themes.iter().enumerate() {
        code.push_str(&format!("Self::Extra{i} => Some({title:?}),\n"));
    }
    code.push_str("_ => None } } }\n");
    code.push_str("pub(crate) const EXTRA_DOCUMENTS: &[(ThemePreference, &str, &str)] = &[\n");
    for (i, (_, _, dark, light)) in themes.iter().enumerate() {
        code.push_str(&format!(
            "(ThemePreference::Extra{i}, include_str!({:?}), include_str!({:?})),\n",
            dark.to_str().expect("UTF-8 path"),
            light.to_str().expect("UTF-8 path")
        ));
    }
    code.push_str("];\n");
    fs::write(
        PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("extra_themes.rs"),
        code,
    )
    .unwrap();
}
