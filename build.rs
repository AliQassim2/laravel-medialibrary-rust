use std::{env, fs, path::Path};

fn examples(directory: &Path, output: &mut String) {
    let mut entries: Vec<_> = fs::read_dir(directory)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .collect();
    entries.sort();
    for path in entries {
        if path.is_dir() {
            examples(&path, output);
        } else if path.extension().is_some_and(|extension| extension == "md") {
            let markdown = fs::read_to_string(&path).unwrap().replace("\r\n", "\n");
            let name = path
                .to_str()
                .unwrap()
                .replace(|character: char| !character.is_ascii_alphanumeric(), "_");
            for (index, block) in markdown
                .split("```")
                .enumerate()
                .filter(|(i, _)| i % 2 == 1)
            {
                let Some(code) = block.strip_prefix("rust\n") else {
                    continue;
                };
                output.push_str(&format!(
                    "#[tokio::test]\nasync fn {name}_{index}() -> laravel::Result<()> {{\nlet directory = tempfile::tempdir()?;\nlet app = support::application(directory.path());\nsupport::migrate(&app).await;\napp.scope(async || {{\n"
                ));
                output.push_str(include_str!("tests/docs/setup.rs"));
                output.push_str("{\n");
                output.push_str(code);
                output.push_str("}\nOk(())\n}).await\n}\n");
            }
        }
    }
}

fn main() {
    println!("cargo:rerun-if-changed=migrations");
    println!("cargo:rerun-if-changed=tests/support/migrations");
    println!("cargo:rerun-if-changed=docs");
    println!("cargo:rerun-if-changed=tests/docs/setup.rs");
    let mut output = String::new();
    examples(Path::new("docs"), &mut output);
    fs::write(
        Path::new(&env::var_os("OUT_DIR").unwrap()).join("documentation.rs"),
        output,
    )
    .unwrap();
}
