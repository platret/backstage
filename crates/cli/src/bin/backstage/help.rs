//! `backstage --help`: the commands in a few groups a person can scan,
//! built from each command's own one-line description so they never drift.
use super::cli::Cli;
use backstage_cli::ui::{self, Format, style};
use clap::{
    CommandFactory,
    error::{ContextKind, ContextValue, ErrorKind},
};
use std::{io::IsTerminal, process::ExitCode};

/// A visible command and a few ways to use it, shown under its `--help`
/// and in its usage errors.
type Entry = (&'static str, &'static [&'static str]);

/// Each visible command in exactly one group, in reading order.
const GROUPS: &[(&str, &[Entry])] = &[
    (
        "Get started",
        &[
            ("init", &[]),
            (
                "doctor",
                &[
                    "backstage doctor",
                    "backstage doctor --verbose",
                    "backstage doctor --login-timing",
                ],
            ),
            (
                "agents",
                &[
                    "backstage agents",
                    "backstage agents install",
                    "backstage agents project",
                ],
            ),
            ("menubar", &[]),
        ],
    ),
    (
        "Look at the helper",
        &[
            ("screenshot", &[]),
            ("windows", &["backstage windows --app TextEdit"]),
            (
                "elements",
                &["backstage elements --app TextEdit --role AXButton"],
            ),
            ("apps", &[]),
            ("status", &[]),
            (
                "activity",
                &["backstage activity", "backstage activity --all"],
            ),
        ],
    ),
    (
        "Act in the helper",
        &[
            (
                "click",
                &[
                    "backstage click --app TextEdit --name Save",
                    "backstage click --app TextEdit --ref 8123abc.12",
                    "backstage click 1200 880",
                ],
            ),
            (
                "element",
                &[
                    "backstage element press --ref 8123abc.12",
                    "backstage element set-value --ref 8123abc.4 --value \"hello\"",
                    "backstage element pick --ref 8123abc.7 --option 8123abc.9",
                ],
            ),
            ("type", &["backstage type \"hello\""]),
            (
                "key",
                &["backstage key cmd+s", "backstage key escape return"],
            ),
            ("move", &["backstage move 640 400"]),
            ("drag", &["backstage drag 100 200 400 200"]),
            ("scroll", &["backstage scroll 640 400 --dy 3"]),
            ("input", &["backstage input @actions.json"]),
            (
                "open",
                &[
                    "backstage open --app TextEdit",
                    "backstage open ./build/Debug/MyApp.app --env DEBUG=1",
                    "backstage open --app \"Google Chrome\" https://example.com",
                ],
            ),
            ("close", &["backstage close --app TextEdit"]),
            (
                "cleanup",
                &[
                    "backstage cleanup",
                    "backstage cleanup --apply",
                    "backstage cleanup --session 3f9a1c07b2e4 --apply",
                ],
            ),
            (
                "wait",
                &[
                    "backstage wait --app TextEdit",
                    "backstage wait --title Save --gone",
                ],
            ),
            (
                "run",
                &[
                    "backstage run -- /bin/sh -c 'ls \"$HOME/backstage-work\"'",
                    "backstage run --timeout 300 -- xcodebuild test-without-building -xctestrun Tests.xctestrun",
                ],
            ),
            (
                "job",
                &[
                    "backstage job start --name web -- /usr/bin/python3 -m http.server 8000",
                    "backstage job list",
                    "backstage job log 7c2e91a04b3f",
                    "backstage job stop 7c2e91a04b3f",
                ],
            ),
            (
                "collect",
                &[
                    "backstage collect backstage-work/report.pdf",
                    "backstage collect --max-size 200M backstage-work/build.zip",
                ],
            ),
        ],
    ),
    (
        "Prepare the helper",
        &[
            (
                "readiness",
                &[
                    "backstage readiness --tool git",
                    "backstage readiness --tool git --app Xcode",
                ],
            ),
            ("environment", &[]),
            (
                "install-app",
                &[
                    "backstage install-app ./build/Release/Probe.app",
                    "backstage open --app Probe",
                ],
            ),
            ("verify-native", &[]),
        ],
    ),
    (
        "Take over or recover",
        &[
            ("switch", &[]),
            (
                "monitor",
                &[
                    "backstage monitor",
                    "backstage monitor --terminal",
                    "backstage monitor --terminal --read-only",
                    "backstage monitor --port 8800",
                ],
            ),
            ("restart", &[]),
            ("logout", &["backstage logout", "backstage logout --force"]),
            ("start-input", &[]),
        ],
    ),
    (
        "Look after Backstage",
        &[
            ("update", &[]),
            (
                "uninstall",
                &["backstage uninstall", "backstage uninstall --remove-helper"],
            ),
            ("install", &[]),
            ("setup", &[]),
            ("config", &[]),
            (
                "sound",
                &[
                    "backstage sound",
                    "backstage sound on",
                    "backstage sound off",
                ],
            ),
            (
                "agent-guide",
                &[
                    "backstage agent-guide",
                    "backstage agent-guide --skill",
                    "backstage agent-guide --errors",
                ],
            ),
        ],
    ),
];

fn entries() -> impl Iterator<Item = &'static Entry> {
    GROUPS.iter().flat_map(|(_, commands)| commands.iter())
}

fn examples(name: &str) -> &'static [&'static str] {
    entries()
        .find(|(command, _)| *command == name)
        .map_or(&[], |(_, examples)| examples)
}

/// The command line with the grouped help.
pub(super) fn command() -> clap::Command {
    let mut root = Cli::command();

    for (name, examples) in entries().filter(|(_, examples)| !examples.is_empty()) {
        let text = format!("Examples:\n  {}", examples.join("\n  "));
        root = root.mut_subcommand(name, |command| command.after_help(text));
    }

    let mut groups = String::new();

    for (title, commands) in GROUPS {
        groups.push_str(&format!("{title}:\n"));

        for (name, _) in *commands {
            let about = root
                .find_subcommand(name)
                .and_then(|command| command.get_about())
                .map(|about| about.to_string())
                .unwrap_or_default();
            let first = about.lines().next().unwrap_or("").trim_end_matches('.');
            groups.push_str(&format!("  {name:<14} {first}\n"));
        }

        groups.push('\n');
    }

    root.help_template(format!(
        "{{about-with-newline}}\n{{usage-heading}} {{usage}}\n\n{groups}Global options:\n{{options}}\n\nRun backstage COMMAND --help for details. Without a terminal, every command prints JSON."
    ))
}

/// A command line that does not parse, said plainly with an example of
/// what works, as JSON when a program is reading. Help and --version print
/// as usual.
pub(super) fn usage(error: clap::Error) -> ExitCode {
    if matches!(
        error.kind(),
        ErrorKind::DisplayHelp
            | ErrorKind::DisplayVersion
            | ErrorKind::DisplayHelpOnMissingArgumentOrSubcommand
    ) {
        error.exit();
    }

    let arguments: Vec<_> = std::env::args_os().collect();
    let path = visible_path(&arguments);
    let name = (!path.is_empty()).then(|| path.join(" "));
    let message = explain(&error, name.as_deref());
    let example = example_for(&path, &error);

    let format = ui::detect(
        arguments
            .iter()
            .skip(1)
            .take_while(|argument| *argument != "--")
            .any(|argument| argument == "--json"),
        std::env::var("BACKSTAGE_JSON").ok().as_deref(),
        std::io::stdout().is_terminal(),
    );
    ui::set(format);

    match format {
        Format::Json => {
            eprintln!(
                "{}",
                serde_json::json!({
                    "ok": false,
                    "code": "usage",
                    "error": message,
                    "next": backstage_core::error::advice::next(backstage_core::error::Code::Usage, None),
                })
            );
        }
        Format::Human => {
            let help = match &name {
                Some(name) => format!("backstage {name} --help"),
                None => "backstage --help".to_owned(),
            };

            let fix = match example {
                Some(example) => {
                    format!("Try {}, or see {}.", style::cmd(example), style::cmd(help))
                }
                None => format!("See {}.", style::cmd(help)),
            };

            eprintln!("{} {message}\n  {} {fix}", style::fail(), style::dim("→"));
        }
    }

    ExitCode::from(2)
}

/// The visible commands `arguments` name, as clap's partial matches give
/// them, including option-value ownership and aliases. Some validation
/// errors have no Usage context. Commands Backstage runs itself are never
/// suggested.
fn visible_path(arguments: &[std::ffi::OsString]) -> Vec<String> {
    let mut root = Cli::command().ignore_errors(true);
    let matches = root.try_get_matches_from_mut(arguments).ok();
    let mut current = &root;
    let mut matched = matches.as_ref();
    let mut path = Vec::new();

    while let Some((name, nested)) = matched.and_then(clap::ArgMatches::subcommand) {
        let Some(command) = current
            .find_subcommand(name)
            .filter(|command| !command.is_hide_set())
        else {
            break;
        };
        path.push(command.get_name().to_owned());
        current = command;
        matched = Some(nested);
    }

    path
}

/// An example of the command at `path`: one that uses the option that went
/// wrong, when there is one.
fn example_for(path: &[String], error: &clap::Error) -> Option<&'static str> {
    let [command] = path else {
        return None;
    };
    let option = match error.get(ContextKind::InvalidArg) {
        Some(ContextValue::String(value)) => value.split_whitespace().next(),
        _ => None,
    };
    let list = examples(command);

    option
        .filter(|option| option.starts_with('-'))
        .and_then(|option| {
            list.iter()
                .find(|example| example.split_whitespace().any(|word| word == option))
        })
        .or(list.first())
        .copied()
}

/// The choices of a required group as clap names them, `<--app <APP>|--all>`:
/// split on the `|` between choices, never on one inside a value name
/// (`--login <on|off|status>`).
fn choices(argument: &str) -> Option<Vec<&str>> {
    let inner = argument.strip_prefix('<')?.strip_suffix('>')?;
    let (mut depth, mut start, mut parts) = (0usize, 0, Vec::new());

    for (index, character) in inner.char_indices() {
        match character {
            '<' | '[' => depth += 1,
            '>' | ']' => depth = depth.saturating_sub(1),
            '|' if depth == 0 => {
                parts.push(&inner[start..index]);
                start = index + 1;
            }
            _ => {}
        }
    }

    parts.push(&inner[start..]);
    (parts.len() > 1).then_some(parts)
}

/// What was wrong with the command line, in a sentence.
fn explain(error: &clap::Error, name: Option<&str>) -> String {
    let context = |kind| match error.get(kind) {
        Some(ContextValue::String(value)) => Some(value.clone()),
        Some(ContextValue::Strings(values)) => Some(values.join(", ")),
        _ => None,
    };

    let list = |kind| match error.get(kind) {
        Some(ContextValue::Strings(values)) => values.clone(),
        Some(ContextValue::String(value)) => vec![value.clone()],
        _ => Vec::new(),
    };

    // `--tool <NAME>` as `--tool`, `<TEXT>` as TEXT, and a choice of
    // several (`<--app <APP>|--all>`) as `--app or --all`.
    let one = |argument: &str| {
        let word = argument.split_whitespace().next().unwrap_or("");
        word.trim_matches(|c| c == '<' || c == '>' || c == '.' || c == '[' || c == ']')
            .to_owned()
    };

    let bare = |argument: String| match choices(&argument) {
        Some(choices) => choices
            .iter()
            .map(|choice| one(choice))
            .collect::<Vec<_>>()
            .join(" or "),
        None => one(&argument),
    };

    let command = name.map_or("backstage".to_owned(), |name| format!("backstage {name}"));
    let suggestion = |kind| {
        let suggested = list(kind);
        (!suggested.is_empty()).then(|| format!(" Did you mean {}?", suggested.join(" or ")))
    };
    let invalid = context(ContextKind::InvalidArg).map(bare);
    let value = context(ContextKind::InvalidValue);

    match error.kind() {
        ErrorKind::InvalidValue if value.as_deref() == Some("") => {
            format!("{} needs a value.", invalid.unwrap_or_default())
        }
        ErrorKind::InvalidValue | ErrorKind::ValueValidation => {
            let valid = list(ContextKind::ValidValue);
            let mut text = format!(
                "\"{}\" does not work for {}.",
                value.unwrap_or_default(),
                invalid.unwrap_or_default()
            );

            if !valid.is_empty() {
                text.push_str(&format!(" Use {}.", valid.join(", ")));
            } else if error.kind() == ErrorKind::ValueValidation
                && let Some(reason) = std::error::Error::source(error)
            {
                // Backstage's own parsers say what works in a sentence.
                let reason = reason.to_string();
                if reason.ends_with('.') {
                    text.push_str(&format!(" {reason}"));
                }
            }

            text
        }
        ErrorKind::InvalidSubcommand => format!(
            "There is no command {}.{}",
            context(ContextKind::InvalidSubcommand).unwrap_or_default(),
            suggestion(ContextKind::SuggestedSubcommand).unwrap_or_default()
        ),
        ErrorKind::UnknownArgument => {
            let argument = context(ContextKind::InvalidArg).unwrap_or_default();
            if argument.starts_with('-') {
                format!(
                    "{command} has no option {argument}.{}",
                    suggestion(ContextKind::SuggestedArg).unwrap_or_default()
                )
            } else {
                format!("{command} does not take {argument}.")
            }
        }
        ErrorKind::MissingRequiredArgument => {
            let missing: Vec<String> = list(ContextKind::InvalidArg)
                .into_iter()
                .map(bare)
                .collect();
            format!("{command} needs {}.", missing.join(" and "))
        }
        ErrorKind::ArgumentConflict => format!(
            "{} cannot be used with {}.",
            invalid.unwrap_or_default(),
            context(ContextKind::PriorArg).map(bare).unwrap_or_default()
        ),
        ErrorKind::TooManyValues | ErrorKind::WrongNumberOfValues | ErrorKind::TooFewValues => {
            format!("{command} got the wrong number of values.")
        }
        _ => {
            // clap's own first line, without its "error: " prefix.
            let rendered = error.render().to_string();
            let line = rendered
                .lines()
                .next()
                .unwrap_or("")
                .trim_start_matches("error: ");
            let mut chars = line.chars();
            chars.next().map_or(String::new(), |first| {
                first.to_uppercase().collect::<String>() + chars.as_str() + "."
            })
        }
    }
}

/// Every visible command with its full help, as Markdown: the agent
/// plugin's commands reference (a test keeps the plugin's copy equal).
pub(super) fn command_reference() -> String {
    let mut text = String::from(
        "# Backstage commands\n\nGenerated from `backstage --help`. Every command prints \
         JSON when its output is not a terminal (or with `--json`) and exits non-zero on \
         failure.\n",
    );

    // With each command's examples, as `--help` shows them.
    let mut root = command().bin_name("backstage");
    root.build();

    // In the order of `backstage --help`, each command followed by its own
    // subcommands (such as environment rollback).
    for (name, _) in entries() {
        let Some(command) = root.find_subcommand_mut(name) else {
            continue;
        };

        reference_section(&mut text, &format!("backstage {name}"), command);

        let nested: Vec<String> = command
            .get_subcommands()
            .filter(|sub| !sub.is_hide_set() && sub.get_name() != "help")
            .map(|sub| sub.get_name().to_owned())
            .collect();
        for sub in nested {
            if let Some(subcommand) = command.find_subcommand_mut(&sub) {
                reference_section(&mut text, &format!("backstage {name} {sub}"), subcommand);
            }
        }
    }

    text
}

/// One command's section of the reference: its long help, verbatim.
fn reference_section(text: &mut String, title: &str, command: &mut clap::Command) {
    let help = command.render_long_help().to_string();
    text.push_str(&format!(
        "\n## {title}\n\n```text\n{}\n```\n",
        help.trim_end()
    ));
}

#[cfg(test)]
#[path = "help_tests.rs"]
mod tests;
