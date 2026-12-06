mod ask;
mod build;
mod cli;
mod context;
mod dashboard;
mod doctor;
mod flow;
mod inventory;
mod next;
mod project;
mod relay;
mod release;
mod report;
mod say;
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
        Ok(Command::Flow) => {
            flow::print();
            ExitCode::SUCCESS
        }
        Ok(Command::Report) => run(report::print),
        Ok(Command::Doctor) => run(doctor::print),
        Ok(Command::Inventory) => run(inventory::print),
        Ok(Command::Status) => run(status::print),
        Ok(Command::Next) => run(next::print),
        Ok(Command::Build) => run_bool(build::run),
        Ok(Command::Release) => run_bool(release::run),
        Ok(Command::Context) => run_context(),
        Ok(Command::Ask { provider, goal }) => run_ask(&provider, &goal),
        Ok(Command::Say { message }) => run_say(&message),
        Ok(Command::Relay { source }) => run_relay(&source),
        Ok(Command::Dashboard) => run(dashboard::print),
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

fn run_context() -> ExitCode {
    match Project::discover() {
        Ok(project) => match context::create(&project) {
            Ok(_) => ExitCode::SUCCESS,
            Err(error) => fail(&error),
        },
        Err(error) => fail(&error),
    }
}

fn run_ask(provider: &str, goal: &str) -> ExitCode {
    match Project::discover() {
        Ok(project) => match ask::create(&project, provider, goal) {
            Ok(_) => ExitCode::SUCCESS,
            Err(error) => fail(&error),
        },
        Err(error) => fail(&error),
    }
}

fn run_say(message: &str) -> ExitCode {
    match Project::discover() {
        Ok(project) => match say::create(&project, message) {
            Ok(_) => ExitCode::SUCCESS,
            Err(error) => fail(&error),
        },
        Err(error) => fail(&error),
    }
}

fn run_relay(source: &str) -> ExitCode {
    match Project::discover() {
        Ok(project) => match relay::create(&project, source) {
            Ok(_) => ExitCode::SUCCESS,
            Err(error) => fail(&error),
        },
        Err(error) => fail(&error),
    }
}

fn fail(error: &str) -> ExitCode {
    eprintln!("Dame error: {error}");
    ExitCode::FAILURE
}
