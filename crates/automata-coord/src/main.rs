//! The graph helpers over stdin and stdout.
//!
//! `scripts/coord/dispatch.py` is stdlib-only, so it cannot link Rust. This
//! binary is the seam, and it answers two questions:
//!
//! - **The graph-impact protocol** (no subcommand): it reads `<id><TAB><glob>`
//!   lines on standard input, opens the graph at `--root`, and writes the
//!   completeness line followed by the sorted conflict lines. The protocol is
//!   documented on [`automata_coord::impact`], and the library holds every decision.
//! - **The test selection** (`tests for`, `tests since`, `symbols of`): the
//!   same answer the model's capabilities get, for a human or a script. The
//!   protocol is documented on [`automata_coord::selection`], and the graph's
//!   [`automata_graph::tests`] module holds the semantics.
//!
//! Exit codes
//!   0  the answer was written
//!   1  the input is wrong: a malformed line, a glob outside the workspace, a
//!      symbol identity with no project or no key
//!   2  the graph exists but could not be read, there is no graph at all, or
//!      git refused the revision

use std::io::Read;
use std::path::PathBuf;
use std::process::ExitCode;

use automata_coord::impact::{CoordError, impact_conflicts, parse_scopes, render};
use automata_coord::selection::{
    Diff, RowLimit, parse_symbol, render as render_selection, render_reach, symbols_reached,
    tests_for_diff, tests_of_symbol,
};

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    match arguments.first().map(String::as_str) {
        Some("tests" | "symbols") => selection_main(&arguments),
        Some("-h" | "--help") => {
            print!("{USAGE}");
            ExitCode::SUCCESS
        }
        _ => impact_main(&arguments),
    }
}

// ------------------------------------------------------------- the impact half

fn impact_main(arguments: &[String]) -> ExitCode {
    let root = match parse_impact_args(arguments) {
        Ok(root) => root,
        Err(message) => {
            eprintln!("COORD_BAD_USAGE: {message}");
            return ExitCode::from(1);
        }
    };
    let mut text = String::new();
    if let Err(error) = std::io::stdin().read_to_string(&mut text) {
        eprintln!("COORD_BAD_STDIN: {error}");
        return ExitCode::from(2);
    }
    let scopes = match parse_scopes(&text) {
        Ok(scopes) => scopes,
        Err(error) => return refuse(&error),
    };
    match impact_conflicts(&root, &scopes) {
        Ok(report) => {
            print!("{}", render(&report));
            ExitCode::SUCCESS
        }
        Err(error) => refuse(&error),
    }
}

/// The one argument the impact protocol takes: the workspace root.
fn parse_impact_args(arguments: &[String]) -> Result<PathBuf, String> {
    let mut root = PathBuf::from(".");
    let mut arguments = arguments.iter();
    while let Some(argument) = arguments.next() {
        match argument.as_str() {
            "--root" => match arguments.next() {
                Some(path) => root = PathBuf::from(path),
                None => return Err(String::from("`--root` needs a path")),
            },
            other => {
                return Err(format!(
                    "unknown argument {other:?}; the only one is --root"
                ));
            }
        }
    }
    Ok(root)
}

// --------------------------------------------------------- the selection half

/// One parsed selection invocation.
struct Invocation {
    /// The command: `for`, `since` or `of`.
    command: String,
    /// The workspace root.
    root: PathBuf,
    /// The symbol or the revision the command names.
    target: String,
    /// How many hops to walk.
    depth: Option<u32>,
    /// Whether the row cap is raised.
    no_limit: bool,
    /// The commit the caller's tree is at.
    head: Option<String>,
    /// Whether help was asked for.
    help: bool,
}

const USAGE: &str = "\
usage: automata-coord tests for [options] <project:key>
       automata-coord tests since [options] <rev>
       automata-coord symbols of [options] <project:key>
       automata-coord [--root <workspace>]          (the impact protocol on stdin)

The same selection the knowledge capabilities answer, for a human or a script.
A selected subset is for iteration; the merge gate runs the full suite.

options:
  --root <path>     the workspace root (default: the current directory)
  --depth <n>       how many hops to walk (default: 2, at most: 8); `tests for`
                    and `symbols of`
  --no-limit        raise the row cap; the answer warns when it is most of the
                    suite; `tests for` only
  --head <sha>      the commit the tree is at; a graph built from another one
                    is refused; `tests for` only. `tests since` and
                    `symbols of` compare the checkout's own HEAD
  -h, --help        this text

An option outside its command's list is refused, not dropped.
";

fn selection_main(arguments: &[String]) -> ExitCode {
    let invocation = match parse_selection_args(arguments) {
        Ok(invocation) => invocation,
        Err(message) => {
            eprintln!("COORD_BAD_USAGE: {message}\n\n{USAGE}");
            return ExitCode::from(1);
        }
    };
    if invocation.help {
        print!("{USAGE}");
        return ExitCode::SUCCESS;
    }
    match dispatch(&invocation) {
        Ok(output) => {
            print!("{output}");
            ExitCode::SUCCESS
        }
        Err(error) => refuse(&error),
    }
}

fn dispatch(invocation: &Invocation) -> Result<String, CoordError> {
    match invocation.command.as_str() {
        "for" => {
            let symbol = parse_symbol(&invocation.target)
                .map_err(|message| CoordError::Usage { message })?;
            let limit = if invocation.no_limit {
                RowLimit::Unlimited
            } else {
                RowLimit::Default
            };
            let selection = tests_of_symbol(
                &invocation.root,
                &symbol,
                invocation.depth,
                limit,
                invocation.head.as_deref(),
            )?;
            Ok(render_selection_direct(&selection))
        }
        "since" => {
            let answer = tests_for_diff(&invocation.root, &Diff::Rev(invocation.target.clone()))?;
            Ok(render_selection(&answer))
        }
        "of" => {
            let test = parse_symbol(&invocation.target)
                .map_err(|message| CoordError::Usage { message })?;
            let reach = symbols_reached(&invocation.root, &test, invocation.depth)?;
            Ok(render_reach(&reach))
        }
        other => Err(CoordError::Usage {
            message: format!("`{other}` is not `for`, `since` or `of`"),
        }),
    }
}

/// A one-symbol selection rendered like a diff answer with no path lines.
fn render_selection_direct(selection: &automata_graph::tests::TestSelection) -> String {
    let answer = automata_coord::selection::Answer {
        changed: Vec::new(),
        selection: selection.clone(),
    };
    render_selection(&answer)
}

/// Parse the selection command line.
///
/// The positional argument is the symbol or the revision; everything else is a
/// named option. A flag the command does not accept is refused rather than
/// ignored, because an ignored flag reports an answer the caller did not ask
/// for.
fn parse_selection_args(arguments: &[String]) -> Result<Invocation, String> {
    let mut args = arguments.iter();
    let verb = args.next().ok_or("missing `tests` or `symbols`")?;
    let command = match verb.as_str() {
        "tests" => args.next().ok_or("`tests` needs `for` or `since`")?.clone(),
        "symbols" => {
            let word = args.next().ok_or("`symbols` needs `of`")?;
            if word.as_str() != "of" {
                return Err(format!("`symbols` takes `of`, not `{word}`"));
            }
            String::from("of")
        }
        other => return Err(format!("`{other}` is not `tests` or `symbols`")),
    };
    let mut invocation = Invocation {
        command,
        root: PathBuf::from("."),
        target: String::new(),
        depth: None,
        no_limit: false,
        head: None,
        help: false,
    };
    while let Some(argument) = args.next() {
        match argument.as_str() {
            "--root" => {
                let value = args.next().ok_or("`--root` needs a path")?;
                invocation.root = PathBuf::from(value);
            }
            "--depth" => {
                let value = args.next().ok_or("`--depth` needs a number")?;
                let depth: u32 = value
                    .parse()
                    .map_err(|_| format!("`--depth {value}` is not a number of hops"))?;
                invocation.depth = Some(depth);
            }
            "--no-limit" => invocation.no_limit = true,
            "--head" => {
                let value = args.next().ok_or("`--head` needs a commit")?;
                invocation.head = Some(value.clone());
            }
            "-h" | "--help" => invocation.help = true,
            other if other.starts_with('-') => {
                return Err(format!("unknown option `{other}`"));
            }
            other if invocation.target.is_empty() => other.clone_into(&mut invocation.target),
            other => return Err(format!("unexpected second argument `{other}`")),
        }
    }
    if !invocation.help && invocation.target.is_empty() {
        return Err(format!(
            "`{}` needs a symbol or a revision",
            invocation.command
        ));
    }
    if let Some(flag) = invocation.unused_option() {
        return Err(format!(
            "`{}` does not take `{flag}`; an option this command ignores is refused \
             rather than dropped",
            invocation.command
        ));
    }
    Ok(invocation)
}

impl Invocation {
    /// The first option the caller passed that this command does not use.
    ///
    /// `for` honours all four. `since` reads the checkout's own `HEAD` and the
    /// diff's own depth, so `--depth`, `--no-limit` and `--head` have nothing
    /// to change. `of` walks one test's reach, which has no row cap and takes
    /// the checkout's own `HEAD` rather than an override, so `--no-limit` and
    /// `--head` have nothing to change.
    fn unused_option(&self) -> Option<&'static str> {
        let (depth, no_limit, head) = match self.command.as_str() {
            "since" => (self.depth.is_some(), self.no_limit, self.head.is_some()),
            "of" => (false, self.no_limit, self.head.is_some()),
            _ => (false, false, false),
        };
        if depth {
            Some("--depth")
        } else if no_limit {
            Some("--no-limit")
        } else if head {
            Some("--head")
        } else {
            None
        }
    }
}

fn refuse(error: &CoordError) -> ExitCode {
    eprintln!("{}: {error}", error.code());
    eprintln!("hint: {}", error.hint());
    ExitCode::from(error.exit_code())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(args: &[&str]) -> Result<Invocation, String> {
        let owned: Vec<String> = args.iter().map(|arg| (*arg).to_owned()).collect();
        parse_selection_args(&owned)
    }

    #[test]
    fn each_command_takes_its_own_target() -> Result<(), String> {
        let tests = parse(&["tests", "for", "core:src/a.rs#f"])?;
        assert_eq!(tests.command, "for");
        assert_eq!(tests.target, "core:src/a.rs#f");
        let since = parse(&["tests", "since", "HEAD~2"])?;
        assert_eq!(since.command, "since");
        assert_eq!(since.target, "HEAD~2");
        let of = parse(&["symbols", "of", "core:src/a.rs#t"])?;
        assert_eq!(of.command, "of");
        Ok(())
    }

    #[test]
    fn options_are_read_in_any_position_and_unknown_ones_are_refused() -> Result<(), String> {
        let invocation = parse(&[
            "tests",
            "for",
            "core:src/a.rs#f",
            "--root",
            "/tmp/ws",
            "--depth",
            "3",
            "--no-limit",
            "--head",
            "abc",
        ])?;
        assert_eq!(invocation.root, PathBuf::from("/tmp/ws"));
        assert_eq!(invocation.depth, Some(3));
        assert!(invocation.no_limit);
        assert_eq!(invocation.head.as_deref(), Some("abc"));
        assert!(parse(&["tests", "for", "core:x#y", "--bogus"]).is_err());
        assert!(parse(&["tests", "for"]).is_err());
        assert!(parse(&["symbols", "from", "core:x#y"]).is_err());
        Ok(())
    }

    #[test]
    fn an_option_a_command_does_not_use_is_refused() -> Result<(), String> {
        for (args, flag) in [
            (&["tests", "since", "HEAD", "--depth", "3"][..], "--depth"),
            (&["tests", "since", "HEAD", "--no-limit"][..], "--no-limit"),
            (&["tests", "since", "HEAD", "--head", "abc"][..], "--head"),
            (
                &["symbols", "of", "core:x#y", "--no-limit"][..],
                "--no-limit",
            ),
            (
                &["symbols", "of", "core:x#y", "--head", "abc"][..],
                "--head",
            ),
        ] {
            let refused = parse(args);
            let Err(message) = refused else {
                return Err(format!("{args:?} must refuse, but it parsed"));
            };
            assert!(message.contains(flag), "{args:?}: {message}");
            assert!(message.contains("refused rather than dropped"), "{message}");
        }
        // The options each command does use still parse.
        let since = parse(&["tests", "since", "HEAD", "--root", "/tmp/ws"])?;
        assert_eq!(since.root, PathBuf::from("/tmp/ws"));
        let of = parse(&["symbols", "of", "core:x#y", "--depth", "3"])?;
        assert_eq!(of.depth, Some(3));
        Ok(())
    }
}
