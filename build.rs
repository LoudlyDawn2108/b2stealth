// Embeds the API settings from `.env` (repo root) into the binary at build time.
// Only the keys below are read; everything else in `.env` is ignored.

use std::fs;

const KEYS: [&str; 5] = [
    "B2STEALTH_API_BASE_URL",
    "B2STEALTH_MODEL",
    "B2STEALTH_API_KEY",
    "B2STEALTH_SYSTEM_PROMPT",
    "B2STEALTH_REASONING_EFFORT",
];

fn main() {
    println!("cargo:rerun-if-changed=.env");
    let Ok(contents) = fs::read_to_string(".env") else {
        return;
    };
    for line in contents.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let line = line.strip_prefix("export ").unwrap_or(line);
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let key = key.trim();
        if !KEYS.contains(&key) {
            continue;
        }
        let value = value.trim();
        let value = value
            .strip_prefix('"')
            .and_then(|v| v.strip_suffix('"'))
            .or_else(|| value.strip_prefix('\'').and_then(|v| v.strip_suffix('\'')))
            .unwrap_or(value);
        println!("cargo:rustc-env={key}_EMBEDDED={value}");
    }
}
