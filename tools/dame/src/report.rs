use crate::project::Project;

pub fn print(project: &Project) {
    println!("============================================================");
    println!(" DAME — MACKSIE PROJECT REPORT");
    println!("============================================================");
    println!();
    println!("Role");
    println!("  {}", project.role_name());
    println!();
    println!("Repository");
    println!("  Path:   {}", project.root.display());

    if project.is_forge() {
        println!("  Branch: {}", project.git(&["branch", "--show-current"]));
        println!("  Commit: {}", project.git(&["log", "-1", "--oneline"]));

        let status = project.git(&["status", "--short"]);
        println!(
            "  Changes: {}",
            status
                .lines()
                .filter(|line| !line.trim().is_empty())
                .count()
        );

        println!();
        println!("Systems");
        show("Core", project.exists("core/macksie-core/Cargo.toml"));
        show("Frontend", project.exists("frontend/package.json"));
        show("Website", project.exists("web/index.html"));
        show("Plugins", project.exists("plugins"));
        show("Dame", project.exists("tools/dame/Cargo.toml"));
    } else {
        println!(
            "  Branch: {}",
            project.git(&["symbolic-ref", "--short", "HEAD"])
        );
        println!("  Commit: {}", project.git(&["log", "-1", "--oneline"]));
        println!();
        println!("Castle");
        println!("  Central bare repository detected");
        println!("  Ready to receive Forge commits");
    }

    println!();
    println!("Dame 0.1.0 release candidate");
    println!("============================================================");
}

fn show(name: &str, found: bool) {
    println!(
        "  {name:<10} {}",
        if found { "detected" } else { "missing" }
    );
}
