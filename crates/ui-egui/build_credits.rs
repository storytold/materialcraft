//! Embed the suite contributor snapshot using the same table format as PdfCraft.
use serde_json::Value;
use std::fmt::Write as _;
use std::path::Path;

pub(super) fn write() -> Result<(), Box<dyn std::error::Error>> {
    let snapshot = "../../contributors/contributors.json";
    let preferences = "../../contributors/people.toml";
    println!("cargo::rerun-if-changed={snapshot}");
    println!("cargo::rerun-if-changed={preferences}");
    let json: Value = serde_json::from_str(&std::fs::read_to_string(snapshot)?)?;
    if json["repo"] != "storytold/materialcraft" || json["schema"] != 1 || !json["contributors"].as_array().is_some_and(|people| !people.is_empty()) {
        return Err("expected a MaterialCraft contributor snapshot with at least one contributor".into());
    }
    let people = std::fs::read_to_string(preferences)?.parse()?;
    std::fs::write(Path::new(&std::env::var("OUT_DIR")?).join("credits.rs"), generate(&json, &people))?;
    Ok(())
}

fn name(method: &str, v: Option<&str>) -> String {
    match v.map(str::trim).filter(|s| !s.is_empty()) {
        Some(x) => format!(".{method}({x:?})"),
        None => String::new(),
    }
}

fn string_literal(row: &Value, field: &str) -> String {
    format!("{:?}", row.get(field).and_then(Value::as_str).unwrap_or(""))
}

fn count(row: &Value, field: &str) -> u64 {
    row.get(field).and_then(Value::as_u64).unwrap_or(0)
}

fn rows<'a>(json: &'a Value, field: &str) -> &'a [Value] {
    json.get(field).and_then(Value::as_array).map(Vec::as_slice).unwrap_or_default()
}

fn generate(json: &Value, people: &toml::Table) -> String {
    let mut output = String::new();
    let _ = writeln!(output, "/// The credits tables baked from contributors/contributors.json.");
    let _ = writeln!(output, "pub(crate) fn credits() -> Credits {{");
    let _ = writeln!(output, "    let contributors: Vec<Contributor> = vec![");
    for c in rows(json, "contributors") {
        let login = c.get("login").and_then(Value::as_str).unwrap_or("");
        if login.is_empty() {
            continue;
        }
        // Names only from a verified, self-chosen people.toml entry.
        let entry = people.get("people").and_then(|p| p.get(login)).filter(|_| c.get("people_entry").and_then(Value::as_bool) == Some(true));
        let field = |k: &str| entry.and_then(|e| e.get(k)).and_then(toml::Value::as_str);
        let synced = entry.and_then(|e| e.get("sync_github_name")).and_then(toml::Value::as_bool) == Some(true);
        let display =
            field("display_name").filter(|s| !s.trim().is_empty()).or_else(|| if synced { c.get("github_name").and_then(Value::as_str) } else { None });
        let _ = writeln!(
            output,
            "        Contributor::new({login:?}){}{}.profile({:?}).counts({}, {}).lines({}, {}).binary({}, {}).active({}, {}),",
            name("display_name", display),
            name("real_name", field("real_name")),
            format!("https://github.com/{login}"),
            count(c, "prs"),
            count(c, "commits"),
            count(c, "lines_added"),
            count(c, "lines_deleted"),
            count(c, "binary_added"),
            count(c, "binary_deleted"),
            string_literal(c, "first_commit"),
            string_literal(c, "last_commit"),
        );
    }
    let _ = writeln!(output, "    ];");
    let _ = writeln!(output, "    let models: Vec<ModelCredit> = vec![");
    for m in rows(json, "models") {
        let _ = writeln!(
            output,
            "        ModelCredit::new({}, {}, {}).work({}, {}, {}),",
            string_literal(m, "company"),
            string_literal(m, "model"),
            string_literal(m, "version"),
            count(m, "commits"),
            count(m, "lines_added"),
            count(m, "lines_deleted"),
        );
    }
    let _ = writeln!(output, "    ];");
    let _ = writeln!(output, "    Credits::new(contributors, models, {})", count(json, "commits"));
    let _ = writeln!(output, "}}");
    output
}
