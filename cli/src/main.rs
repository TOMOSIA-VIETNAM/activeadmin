mod entity;
mod history;
mod install;
mod locks;
mod project;
mod records;
mod resource;
mod saved_views;
mod scaffold;
mod versions;

use std::process::ExitCode;

const USAGE: &str = "\
Commands for the Station admin panel.

  cargo station records --help    use the station's REST API from any directory

Run inside a Loco app:

  cargo station install           add the panel to the app
  cargo station resource <name>   manage a table, e.g. `resource product`
  cargo station resource --all    manage every table, with its relations
  cargo station history           keep track of who changed what
  cargo station saved-views       let users save lists under a name
  cargo station locks             tell who is editing a record
  cargo station versions          keep what a record held after each save
";

fn main() -> ExitCode {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    // Cargo runs `cargo-station station ...`.
    if args.first().is_some_and(|a| a == "station") {
        args.remove(0);
    }
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    if matches!(args.as_slice(), ["--help" | "-h" | "help"]) {
        println!("{USAGE}\n{}", scaffold::help());
        return ExitCode::SUCCESS;
    }

    let result = if let ["records", rest @ ..] = args.as_slice() {
        records::run(rest)
    } else {
        generate(&args)
    };

    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("{message}");
            ExitCode::FAILURE
        }
    }
}

fn generate(args: &[&str]) -> Result<(), String> {
    project::Project::find().and_then(|project| match args {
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
    })
}
