//! Embeds `templates/gen` (written by `pnpm --filter @repo/email export:rust`) in the binary, so a
//! deployed process never reads mail templates from the build machine's disk (ENG-601). Without an
//! export the list is empty and the process refuses to boot (`Renderer::ensure`).

use std::path::{Path, PathBuf};

fn main() {
    let manifest_dir = std::env::var("CARGO_MANIFEST_DIR").unwrap_or_else(|e| panic!("{e}"));
    let out_dir = std::env::var("OUT_DIR").unwrap_or_else(|e| panic!("{e}"));
    let root = Path::new(&manifest_dir).join("templates/gen");
    println!("cargo:rerun-if-changed={}", root.display());
    let mut files = Vec::new();
    collect(&root, &root, &mut files);
    files.sort();
    let mut out = String::from("pub(crate) static EMBEDDED: &[(&str, &str)] = &[\n");
    for (rel, abs) in &files {
        out.push_str(&format!("    ({rel:?}, include_str!({abs:?})),\n"));
    }
    out.push_str("];\n");
    std::fs::write(Path::new(&out_dir).join("templates.rs"), out)
        .unwrap_or_else(|e| panic!("write templates.rs: {e}"));
    if !files.iter().any(|(rel, _)| rel == "manifest.json") {
        println!(
            "cargo:warning=mail templates not exported: run `pnpm --filter @repo/email export:rust` and rebuild, or the binary refuses to boot"
        );
    }
}

/// The exported files under `dir`: `(path relative to root with '/', absolute path)`.
fn collect(root: &Path, dir: &Path, out: &mut Vec<(String, PathBuf)>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect(root, &path, out);
            continue;
        }
        let keep = matches!(
            path.extension().and_then(|e| e.to_str()),
            Some("json" | "html" | "txt")
        );
        if !keep {
            continue;
        }
        if let Ok(rel) = path.strip_prefix(root) {
            let rel = rel
                .components()
                .map(|c| c.as_os_str().to_string_lossy().into_owned())
                .collect::<Vec<_>>()
                .join("/");
            out.push((rel, path));
        }
    }
}
