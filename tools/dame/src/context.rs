use crate::project::Project;
use std::{env, fmt::Write, fs, path::PathBuf};

pub fn create(project: &Project) -> Result<PathBuf, String> {
    let status = project.git(&["status", "--short"]);
    let changes: Vec<&str> = status
        .lines()
        .filter(|line| !line.trim().is_empty())
        .collect();

    let mut report = String::new();

    writeln!(
        report,
        "============================================================"
    )
    .unwrap();
    writeln!(report, " DAME CONTEXT — AI HANDOFF").unwrap();
    writeln!(
        report,
        "============================================================"
    )
    .unwrap();
    writeln!(report).unwrap();

    writeln!(report, "Repository").unwrap();
    writeln!(report, "  Root:   {}", project.root.display()).unwrap();
    writeln!(
        report,
        "  Branch: {}",
        project.git(&["branch", "--show-current"])
    )
    .unwrap();
    writeln!(
        report,
        "  Commit: {}",
        project.git(&["log", "-1", "--oneline"])
    )
    .unwrap();
    writeln!(report, "  Changes: {}", changes.len()).unwrap();
    writeln!(report).unwrap();

    writeln!(report, "Systems").unwrap();
    system(
        &mut report,
        "Core",
        project.exists("core/macksie-core/Cargo.toml"),
    );
    system(
        &mut report,
        "Frontend",
        project.exists("frontend/package.json"),
    );
    system(&mut report, "Website", project.exists("web/index.html"));
    system(&mut report, "Plugins", project.exists("plugins"));
    system(&mut report, "Dame", project.exists("tools/dame/Cargo.toml"));
    writeln!(report).unwrap();

    writeln!(report, "Changed paths").unwrap();
    if changes.is_empty() {
        writeln!(report, "  Clean").unwrap();
    } else {
        for line in changes.iter().take(30) {
            writeln!(report, "  {line}").unwrap();
        }

        if changes.len() > 30 {
            writeln!(report, "  ... {} more", changes.len() - 30).unwrap();
        }
    }

    writeln!(report).unwrap();
    writeln!(report, "Recent commits").unwrap();
    for line in project
        .git(&["log", "-5", "--oneline", "--decorate"])
        .lines()
    {
        writeln!(report, "  {line}").unwrap();
    }

    writeln!(report).unwrap();
    writeln!(report, "Protected path").unwrap();
    let protected = project.git(&["status", "--short", "--", "web/maxwell-profile"]);
    writeln!(
        report,
        "  web/maxwell-profile: {}",
        if protected.trim().is_empty() {
            "SAFE"
        } else {
            "ATTENTION"
        }
    )
    .unwrap();

    writeln!(report).unwrap();
    writeln!(report, "Round 7").unwrap();
    writeln!(report, "  PASS — AI context bundle created").unwrap();
    writeln!(
        report,
        "============================================================"
    )
    .unwrap();

    let home = env::var("HOME").unwrap_or_else(|_| "/tmp".into());
    let directory = PathBuf::from(home).join(".macksie/reports");
    fs::create_dir_all(&directory)
        .map_err(|error| format!("cannot create report directory: {error}"))?;

    let path = directory.join("dame-context.txt");
    fs::write(&path, &report).map_err(|error| format!("cannot write context bundle: {error}"))?;

    print!("{report}");
    println!();
    println!("Saved to: {}", path.display());

    Ok(path)
}

fn system(report: &mut String, name: &str, found: bool) {
    writeln!(
        report,
        "  {name:<10} {}",
        if found { "detected" } else { "missing" }
    )
    .unwrap();
}
