use crate::project::Project;

pub fn print(project: &Project) {
    let dame_changes = project.git(&["status", "--short", "--", "tools/dame"]);
    let protected_changes = project.git(&["status", "--short", "--", "web/maxwell-profile"]);

    println!("============================================================");
    println!(" DAME NEXT — ROAD TO ROUND 10");
    println!("============================================================");
    println!();

    println!("Current state");
    println!(
        "  Dame source:       {}",
        if dame_changes.trim().is_empty() {
            "committed"
        } else {
            "in development"
        }
    );
    println!(
        "  Protected profile: {}",
        if protected_changes.trim().is_empty() {
            "safe"
        } else {
            "attention required"
        }
    );

    println!();
    println!("Remaining rounds");
    println!("  6  Unified build command");
    println!("  7  AI context bundle");
    println!("  8  Native Dame installation");
    println!("  9  Release validation");
    println!(" 10  Ship Dame v0.1.0 to the Macksie server");

    println!();
    println!("Round 5");
    println!("  PASS — roadmap awareness established");
    println!("============================================================");
}
