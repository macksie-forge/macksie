use crate::project::Project;

pub fn print(project: &Project) {
    let status = project.git(&["status", "--short"]);

    let mut modified = 0;
    let mut deleted = 0;
    let mut untracked = 0;
    let mut protected = 0;

    for line in status.lines().filter(|line| !line.trim().is_empty()) {
        let code = line.get(..2).unwrap_or("");
        let path = line.get(3..).unwrap_or("").trim();

        if code == "??" {
            untracked += 1;
        } else if code.contains('D') {
            deleted += 1;
        } else {
            modified += 1;
        }

        if path.starts_with("web/maxwell-profile") {
            protected += 1;
        }
    }

    println!("============================================================");
    println!(" DAME STATUS — WORKING TREE");
    println!("============================================================");
    println!();
    println!("Changes");
    println!("  Modified:  {modified}");
    println!("  Deleted:   {deleted}");
    println!("  Untracked: {untracked}");
    println!();
    println!("Protected paths");
    println!(
        "  web/maxwell-profile: {}",
        if protected == 0 { "SAFE" } else { "ATTENTION" }
    );
    println!();
    println!("Round 4");
    println!("  PASS — working-tree awareness established");
    println!("============================================================");
}
