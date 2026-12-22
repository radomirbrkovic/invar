//! `invar context show [--binding | --conventions]` (M1-14, M1-23), and
//! `invar context size [--json | --hook]` (#245).
//!
//! What the agents read, on stdout — and nothing else there, because stdout is
//! what reaches the agent (a hook delivers it as it is). What a person needs to
//! know and the agent does not — a context file that is not recognized, a
//! decision entry that cannot be read — goes to stderr.

use anyhow::Result;
use clap::Subcommand;

use crate::context::{self, Kind};
use crate::fs;

#[derive(Debug, Subcommand)]
pub enum Command {
    /// Print the context the agents read, each source labelled with its origin.
    ///
    /// Without a flag, this is the planner's context: the binding context, then
    /// the whole decision log (every module). Only the planner receives it; the
    /// coder must not see the log (§7).
    ///
    /// `--binding` prints `AI_CONTEXT.md` and `BUSINESS_CONTEXT.md` and
    /// nothing from the log: what a `SessionStart` hook delivers to the main
    /// session.
    ///
    /// `--conventions` prints `AI_CONTEXT.md` and nothing else: what the coder
    /// reads. Never `BUSINESS_CONTEXT.md` and never the log — the coder meets
    /// business rules only as the approved Plan states them (§5c). With
    /// `--hook` it is printed as the JSON a `SubagentStart` hook returns, which
    /// is how the plugin hands it to the coder.
    ///
    /// Both are refused above `context.binding_limit` in `invar.yaml`, because
    /// Claude Code silently moves hook output above 10,000 characters into a
    /// file the agent is not asked to read.
    ///
    /// A context file counts only when its first non-blank line is
    /// `<!-- invar-context: v1 -->`. One without it is reported on stderr and
    /// not loaded. A file holding nothing but the marker, headings and
    /// comments is treated exactly like one that is absent.
    Show(ShowArgs),

    /// Say how long the binding context and the conventions are, as printed, against
    /// `context.binding_limit`.
    ///
    /// For each of the two outputs `context show` prints for a hook (`--binding` and
    /// `--conventions`): its total in characters, labels and framing included, each
    /// context file's share and state, and whether it is above 90% of the limit or
    /// above the limit. It counts with the very function `context show` prints with.
    ///
    /// It never refuses for being over the limit: it is the tool to fix that with,
    /// and exits 0. With `--json`, the document `contracts/formats/context-size.md`
    /// describes. With `--hook`, what the plugin's `SessionStart` hook shows the
    /// developer: one `systemMessage` line when the conventions are above 90% or over
    /// the limit, or the binding context above 90% and within it; nothing otherwise,
    /// and nothing on an error, which `context show --binding` reports in the same
    /// session start.
    Size(SizeArgs),
}

#[derive(Debug, clap::Args)]
pub struct SizeArgs {
    /// Print the sizes as JSON (contracts/formats/context-size.md).
    #[arg(long)]
    pub json: bool,

    /// Print the `SessionStart` hook's warning line as a `systemMessage`, or
    /// nothing.
    #[arg(long, conflicts_with = "json")]
    pub hook: bool,
}

#[derive(Debug, clap::Args)]
pub struct ShowArgs {
    /// Print only the binding context: both context files, nothing from the
    /// decision log.
    #[arg(long)]
    pub binding: bool,

    /// Print only the conventions: `AI_CONTEXT.md`, nothing from
    /// `BUSINESS_CONTEXT.md` or the decision log. What the coder reads.
    #[arg(long, conflicts_with = "binding")]
    pub conventions: bool,

    /// With `--conventions`: print them as a `SubagentStart` hook's
    /// `additionalContext`, the one channel that reaches a sub-agent
    /// (`plugin/NOTES.md` §17). Prints nothing when there are none.
    //
    // Both rules are spelled out: clap does not check `requires` once the
    // argument it requires is excluded by a conflict, so `--binding --hook`
    // passed as plain `--binding` with `requires` alone.
    #[arg(long, requires = "conventions", conflicts_with = "binding")]
    pub hook: bool,
}

/// `text` as a `SubagentStart` hook's output: one JSON line carrying it as
/// `additionalContext`, or nothing at all when there is nothing to deliver —
/// so that absent and empty conventions stay indistinguishable (§5).
///
/// The JSON form is the one the M1-22 spike saw reach a sub-agent; the hook's
/// payload on stdin is not read, because the plugin's matcher already chose
/// the agent.
pub fn subagent_start(text: &str) -> String {
    if text.is_empty() {
        return String::new();
    }
    let output = serde_json::json!({
        "hookSpecificOutput": {
            "hookEventName": "SubagentStart",
            "additionalContext": text,
        }
    });
    format!("{output}\n")
}

pub fn run(command: Command) -> Result<()> {
    match command {
        Command::Show(args) => show(args),
        Command::Size(args) => size(args),
    }
}

/// The version of the document `context size --json` prints.
pub const SIZE_VERSION: &str = "1.0.0";

fn size(args: SizeArgs) -> Result<()> {
    let measured = (|| -> Result<_> {
        let root = fs::project_root()?;
        let config = super::config(&root)?;
        let binding = context::load_binding(&root)?;
        Ok((
            config.context.binding_limit,
            binding.measure(Kind::Binding),
            binding.measure(Kind::Conventions),
        ))
    })();
    if args.hook {
        // Silent on an error: `context show --binding` runs in the same session start
        // and reports it.
        if let Ok((limit, binding, conventions)) = measured
            && let Some(line) = context::warning_line(&binding, &conventions, limit)
        {
            println!("{}", serde_json::json!({ "systemMessage": line }));
        }
        return Ok(());
    }
    let (limit, binding, conventions) = measured?;
    if args.json {
        println!("{}", size_json(limit, &[&binding, &conventions]));
    } else {
        print!("{}", size_text(limit, &[&binding, &conventions]));
    }
    Ok(())
}

/// `context size --json`: contracts/formats/context-size.md. Its keys in the order
/// the contract lists them.
pub fn size_json(limit: usize, outputs: &[&context::Measured]) -> String {
    #[derive(serde::Serialize)]
    struct Document {
        size: &'static str,
        limit: usize,
        outputs: Vec<Output>,
    }
    #[derive(serde::Serialize)]
    struct Output {
        kind: &'static str,
        total: usize,
        framing: usize,
        level: &'static str,
        files: Vec<FileOut>,
    }
    #[derive(serde::Serialize)]
    struct FileOut {
        name: &'static str,
        state: &'static str,
        characters: usize,
    }
    let document = Document {
        size: SIZE_VERSION,
        limit,
        outputs: outputs
            .iter()
            .map(|measured| Output {
                kind: kind_name(measured.kind),
                total: measured.total,
                framing: measured.framing,
                level: measured.level(limit).as_str(),
                files: measured
                    .files
                    .iter()
                    .map(|file| FileOut {
                        name: file.name,
                        state: file.state.as_str(),
                        characters: file.chars,
                    })
                    .collect(),
            })
            .collect(),
    };
    serde_json::to_string_pretty(&document).expect("a size serializes")
}

fn kind_name(kind: Kind) -> &'static str {
    match kind {
        Kind::Binding => "binding",
        Kind::Conventions => "conventions",
    }
}

/// `context size`, for a person: each output, its level, and its parts.
pub fn size_text(limit: usize, outputs: &[&context::Measured]) -> String {
    let mut out = String::new();
    for measured in outputs {
        let name = match measured.kind {
            Kind::Binding => "binding context",
            Kind::Conventions => "conventions",
        };
        let level = match measured.level(limit) {
            context::Level::Ok => "",
            context::Level::Near => ", above 90% of the limit",
            context::Level::Over => ", over the limit: `invar context show` refuses it",
        };
        out.push_str(&format!(
            "{name}: {} of {limit} characters (`context.binding_limit`){level}\n",
            measured.total
        ));
        for file in &measured.files {
            out.push_str(&format!(
                "  {:<20} {} characters{}\n",
                file.name,
                file.chars,
                file.state.note()
            ));
        }
        out.push_str(&format!(
            "  {:<20} {} characters\n",
            "labels and framing", measured.framing
        ));
    }
    out
}

fn show(args: ShowArgs) -> Result<()> {
    let root = fs::project_root()?;
    let config = super::config(&root)?;
    let binding = context::load_binding(&root)?;

    let kind = match (args.binding, args.conventions) {
        (_, true) => Some(Kind::Conventions),
        (true, false) => Some(Kind::Binding),
        (false, false) => None,
    };

    // Only the files this output carries are reported: `--conventions` has
    // nothing to say about `BUSINESS_CONTEXT.md`, not even its name.
    for name in binding.unrecognized_in(kind.unwrap_or(Kind::Binding)) {
        eprintln!(
            "warning: {name} exists but is not recognized, so it is not loaded: its first \
             non-blank line must be `{}`",
            context::MARKER
        );
    }

    if let Some(kind) = kind {
        let text = binding.render_as_within(kind, config.context.binding_limit)?;
        if args.hook {
            print!("{}", subagent_start(&text));
        } else {
            print!("{text}");
        }
        return Ok(());
    }

    let decisions = context::load_decisions(&root)?;
    for (path, problems) in &decisions.unreadable {
        eprintln!(
            "warning: {} is not a valid decision entry; skipped:\n{}",
            path.display(),
            problems.render(path).trim_end()
        );
    }

    let text = context::planner_output(&binding, &decisions);
    if text.is_empty() {
        println!("nothing to show: no context file is loaded, and the decision log has no entries");
    } else {
        print!("{text}");
    }
    Ok(())
}
