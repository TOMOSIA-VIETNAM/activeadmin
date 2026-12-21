//! Scriptable client for the scoped REST API. The server owns record policies.

use std::{
    fs,
    io::{self, Read, Write},
};

use reqwest::Method;
use serde_json::value::RawValue;

use crate::api::{self, Api, Catalog, Target};

struct Command<'a> {
    method: Method,
    target: Target<'a>,
    input: Option<&'a str>,
}

impl<'a> Command<'a> {
    fn parse(args: &[&'a str], messages: &Catalog) -> Result<Self, String> {
        let usage = || messages.text("usage").to_string();
        let (method, record, input) = match args {
            ["openapi"] => (Method::GET, None, None),
            ["list", name, ..] => (Method::GET, Some((*name, None)), None),
            ["show", name, id] => (Method::GET, Some((*name, Some(*id))), None),
            ["create", name, "--input", input] => (Method::POST, Some((*name, None)), Some(*input)),
            ["update", name, id, "--input", input] => {
                (Method::PATCH, Some((*name, Some(*id))), Some(*input))
            }
            ["delete", name, id] => (Method::DELETE, Some((*name, Some(*id))), None),
            _ => return Err(usage()),
        };
        let mut command = Self {
            method,
            input,
            target: Target::new(record, messages)?,
        };
        if let ["list", _, options @ ..] = args {
            for option in options.chunks(2) {
                let [flag, value] = option else {
                    return Err(usage());
                };
                let slot = match *flag {
                    "--page" => &mut command.target.page,
                    "--per-page" => &mut command.target.per_page,
                    _ => return Err(usage()),
                };
                if slot.is_some() {
                    return Err(usage());
                }
                *slot = Some(value.parse().map_err(|_| messages.text("pagination"))?);
            }
        }
        Ok(command)
    }
}

fn input(path: &str, messages: &Catalog) -> Result<Vec<u8>, String> {
    let bytes = if path == "-" {
        let mut bytes = Vec::new();
        io::stdin().lock().read_to_end(&mut bytes).map(|_| bytes)
    } else {
        fs::read(path)
    }
    .map_err(|_| messages.text("input_read"))?;
    if !serde_json::from_slice::<&RawValue>(&bytes).is_ok_and(|json| json.get().starts_with('{')) {
        return Err(messages.text("input_json").into());
    }
    Ok(bytes)
}

pub(crate) async fn run(args: &[&str]) -> Result<(), String> {
    let (locale, messages) = api::messages();
    if matches!(args, [] | ["-h" | "--help" | "help"]) {
        println!("{}", messages.text("usage"));
        return Ok(());
    }
    let command = Command::parse(args, &messages)?;
    let api = Api::from_env(&locale, messages)?;
    let body = command
        .input
        .map(|path| input(path, &api.messages))
        .transpose()?;
    let response = api.send(command.method, &command.target, body).await?;
    writeln!(io::stdout().lock(), "{}", response.get())
        .map_err(|_| api.messages.text("output").into())
}
