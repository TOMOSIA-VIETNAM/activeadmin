mod api;
mod entity;
mod history;
mod install;
mod locks;
mod mcp;
mod project;
mod records;
mod resource;
mod saved_views;
mod scaffold;
mod versions;
mod webhooks;

use std::process::ExitCode;

const USAGE: &str = "\
Commands for the ActiveAdmin panel.

  cargo activeadmin records --help    use the panel's REST API from any directory
  cargo activeadmin mcp --help        start the MCP server over stdio

Run inside a Loco app:

  cargo activeadmin install           add the panel to the app
  cargo activeadmin resource <name>   manage a table, e.g. `resource product`
  cargo activeadmin resource --all    manage every table, with its relations
  cargo activeadmin history           keep track of who changed what
  cargo activeadmin saved-views       let users save lists under a name
  cargo activeadmin locks             tell who is editing a record
  cargo activeadmin versions          keep what a record held after each save
  cargo activeadmin webhooks          a delivery log, to send webhooks on changes
";

fn main() -> ExitCode {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    // Cargo runs `cargo-activeadmin activeadmin ...`.
    if args.first().is_some_and(|a| a == "activeadmin") {
        args.remove(0);
    }
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    if matches!(args.as_slice(), ["--help" | "-h" | "help"]) {
        println!("{USAGE}\n{}", scaffold::help());
        return ExitCode::SUCCESS;
    }

    let result = match args.as_slice() {
        ["records", rest @ ..] => api::run(records::run(rest)),
        ["mcp", rest @ ..] => api::run(mcp::run(rest)),
        _ => generate(&args),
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
        ["webhooks"] => webhooks::run(&project),
        [kind, rest @ ..] if scaffold::Kind::parse(kind).is_some() => {
            scaffold::run(&project, kind, rest)
        }
        _ => Err(format!("{USAGE}\n{}", scaffold::help())),
    })
}
