mod build;
mod cli;
mod context;
mod doctor;
mod inventory;
mod next;
mod project;
mod release;
mod report;
mod status;

use cli::Command;
use project::Project;
use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();

    match cli::parse(&args) {
        Ok(Command::Help) => {
            print!("{}", cli::help());
            ExitCode::SUCCESS
        }
        Ok(Command::Version) => {
            println!("dame {}", env!("CARGO_PKG_VERSION"));
            ExitCode::SUCCESS
        }
        Ok(Command::Report) => run(report::print),
        Ok(Command::Doctor) => run(doctor::print),
        Ok(Command::Inventory) => run(inventory::print),
        Ok(Command::Status) => run(status::print),
        Ok(Command::Next) => run(next::print),
        Ok(Command::Build) => run_bool(build::run),
        Ok(Command::Context) => match Project::discover() {
            Ok(project) => match context::create(&project) {
                Ok(_) => ExitCode::SUCCESS,
                Err(error) => fail(&error),
            },
            Err(error) => fail(&error),
        },
        Ok(Command::Release) => run_bool(release::run),
        Err(error) => fail(&format!("{error}\n\n{}", cli::help())),
    }
}

fn run(command: fn(&Project)) -> ExitCode {
    match Project::discover() {
        Ok(project) => {
            command(&project);
            ExitCode::SUCCESS
        }
        Err(error) => fail(&error),
    }
}

fn run_bool(command: fn(&Project) -> bool) -> ExitCode {
    match Project::discover() {
        Ok(project) if command(&project) => ExitCode::SUCCESS,
        Ok(_) => ExitCode::FAILURE,
        Err(error) => fail(&error),
    }
}

fn fail(error: &str) -> ExitCode {
    eprintln!("Dame error: {error}");
    ExitCode::FAILURE
}
