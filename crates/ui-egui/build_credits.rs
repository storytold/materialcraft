//! Embed the suite contributor snapshot using the same table format as PdfCraft.
use serde_json::Value;
use std::fmt::Write as _;
use std::path::Path;

pub(super) fn write() -> Result<(), Box<dyn std::error::Error>> {
    let snapshot = "../../contributors/contributors.json";
    let preferences = "../../contributors/people.toml";
    println!("cargo::rerun-if-changed={snapshot}");
    println!("cargo::rerun-if-changed={preferences}");
    let json = serde_json::from_str(&std::fs::read_to_string(snapshot)?)?;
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

fn s(v: &Value, k: &str) -> String {
    format!("{:?}", v.get(k).and_then(Value::as_str).unwrap_or(""))
}

fn n(v: &Value, k: &str) -> u64 {
    v.get(k).and_then(Value::as_u64).unwrap_or(0)
}

fn rows(json: &Value, k: &str) -> Vec<Value> {
    json.get(k).and_then(Value::as_array).cloned().unwrap_or_default()
}

fn generate(json: &Value, people: &toml::Table) -> String {
    let mut o = String::new();
    let _ = writeln!(o, "/// The credits tables baked from contributors/contributors.json.");
    let _ = writeln!(o, "pub(crate) fn credits() -> Credits {{");
    let _ = writeln!(o, "    let contributors: Vec<Contributor> = vec![");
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
            o,
            "        Contributor::new({login:?}){}{}.profile({:?}).counts({}, {}).lines({}, {}).binary({}, {}).active({}, {}),",
            name("display_name", display),
            name("real_name", field("real_name")),
            format!("https://github.com/{login}"),
            n(&c, "prs"),
            n(&c, "commits"),
            n(&c, "lines_added"),
            n(&c, "lines_deleted"),
            n(&c, "binary_added"),
            n(&c, "binary_deleted"),
            s(&c, "first_commit"),
            s(&c, "last_commit"),
        );
    }
    let _ = writeln!(o, "    ];");
    let _ = writeln!(o, "    let models: Vec<ModelCredit> = vec![");
    for m in rows(json, "models") {
        let _ = writeln!(
            o,
            "        ModelCredit::new({}, {}, {}).work({}, {}, {}),",
            s(&m, "company"),
            s(&m, "model"),
            s(&m, "version"),
            n(&m, "commits"),
            n(&m, "lines_added"),
            n(&m, "lines_deleted"),
        );
    }
    let _ = writeln!(o, "    ];");
    let _ = writeln!(o, "    Credits::new(contributors, models, {})", n(json, "commits"));
    let _ = writeln!(o, "}}");
    o
}
