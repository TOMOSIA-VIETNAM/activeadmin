mod entity;
mod history;
mod install;
mod locks;
mod project;
mod resource;
mod saved_views;
mod scaffold;
mod versions;

use std::process::ExitCode;

const USAGE: &str = "\
Generators for the stationmaster admin panel.

Run inside a Loco app:

  cargo stationmaster install           add the panel to the app
  cargo stationmaster resource <name>   manage a table, e.g. `resource product`
  cargo stationmaster resource --all    manage every table, with its relations
  cargo stationmaster history           keep track of who changed what
  cargo stationmaster saved-views       let users save lists under a name
  cargo stationmaster locks             tell who is editing a record
  cargo stationmaster versions          keep what a record held after each save
";

fn main() -> ExitCode {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    // Cargo runs `cargo-stationmaster stationmaster ...`.
    if args.first().is_some_and(|a| a == "stationmaster") {
        args.remove(0);
    }
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    if matches!(args.as_slice(), ["--help" | "-h" | "help"]) {
        println!("{USAGE}\n{}", scaffold::help());
        return ExitCode::SUCCESS;
    }

    let result = project::Project::find().and_then(|project| match args.as_slice() {
        ["install"] => install::run(&project),
        ["resource", "--all"] => resource::run_all(&project, false),
        ["resource", "--all", "--force"] | ["resource", "--force", "--all"] => {
            resource::run_all(&project, true)
        }
        ["resource", name, "--force"] | ["resource", "--force", name] => {
            resource::run(&project, name, true)
        }
        ["resource", name] => resource::run(&project, name, false),
        ["history"] => history::run(&project),
        ["saved-views"] => saved_views::run(&project),
        ["locks"] => locks::run(&project),
        ["versions"] => versions::run(&project),
        [kind, rest @ ..] if scaffold::Kind::parse(kind).is_some() => {
            scaffold::run(&project, kind, rest)
        }
        _ => Err(format!("{USAGE}\n{}", scaffold::help())),
    });

    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("{message}");
            ExitCode::FAILURE
        }
    }
}
