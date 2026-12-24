//! `time COMMAND`: runs one child command through the gateway and reports what it cost.
use dekopon_provider_sdk::provider::{
    Capability, ChildStdin, Code, Exit, Failure, Proposal, Provider, Spawn, SpawnError, Stdout,
    Usage,
};
use dekopon_provider_sdk::{EffectKind, RiskLevel};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::{fmt, io, num::NonZeroU8};

pub struct TimeProvider;

/// Run one child script and report its wall time, fuel and peak memory.
pub struct Run;

#[derive(Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RunInput {
    /// The shell script to run and time.
    script: String,
}

const ABOUT: &str = "Run a command and report its wall time, fuel and peak memory";

const DETAILS: &str = "\
The command runs as it would without `time`, with the same stdin, output and exit status. Then one
line goes to stderr, also when the command fails:

    real 1.84s  fuel 1.28G  peak 41.2 MiB

  real  seconds from the command's start to its end
  fuel  computing work its plugin calls did, summed; compare it between two commands
  peak  the most memory any one plugin call used

Examples:
  time rg foo                        one command, its arguments passed on as given
  time 'fs cat big.json | head'      one quoted argument runs as a script

`time a | b` times only `a`; quote the pipe to time all of it. Shell built-ins such as `echo` are
not plugin calls, so they show no fuel or memory. The command starts in a fresh shell, without your
variables, functions or `> NAME` files, and its warnings come out on stdout. It needs the grants it
needs without `time`. `time` itself costs one more plugin call, which the line leaves out.";

#[derive(clap::Parser)]
#[command(
    name = "time",
    version,
    about = ABOUT,
    after_help = DETAILS,
    override_usage = "time COMMAND [ARG]...\n       time 'SCRIPT'"
)]
pub struct Args {
    /// The command to run and its arguments, or one quoted script
    #[arg(required = true, trailing_var_arg = true, value_name = "COMMAND")]
    command: Vec<String>,
}

impl Provider for TimeProvider {
    const ID: &'static str = "time";
    const COMMAND_WORDS: &'static [&'static str] = &["time"];
    const DESCRIPTION: &'static str = ABOUT;
    type Args = Args;
    type Capabilities = (Run,);

    fn propose(Args { command }: Self::Args, _stdin_piped: bool) -> Result<Proposal<Self>, Usage> {
        Ok(Proposal::to::<Run>(RunInput {
            script: script(command),
        }))
    }
}

/// One argument is a script already. Several are one command, quoted so the child shell reads back
/// exactly these words. An attached file stays unquoted: the shell hands the file over only for a
/// bare `chat-asset:N`, and quoted it is plain text.
fn script(mut command: Vec<String>) -> String {
    if command.len() == 1 {
        return command.remove(0);
    }
    command
        .iter()
        .map(|word| match word.strip_prefix("chat-asset:") {
            Some(number) if number.bytes().all(|byte| byte.is_ascii_digit()) => word.clone(),
            _ => format!("'{}'", word.replace('\'', r"'\''")),
        })
        .collect::<Vec<_>>()
        .join(" ")
}

#[derive(Debug)]
pub enum RunError {
    Spawn(SpawnError),
    /// The command ended, but its output could not all be read.
    Output {
        cause: io::Error,
        report: String,
    },
    /// The command's own failure, which `time` passes on.
    Command {
        status: NonZeroU8,
        report: String,
    },
}

impl fmt::Display for RunError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Spawn(refusal) => write!(formatter, "time: {refusal}"),
            Self::Output { cause, report } => write!(
                formatter,
                "time: the command's output could not be read: {cause}\n{report}"
            ),
            Self::Command { report, .. } => formatter.write_str(report),
        }
    }
}

impl Failure for RunError {
    fn code(&self) -> Code {
        match self {
            Self::Spawn(_) => Code::new("spawn-refused"),
            Self::Output { .. } => Code::new("output-unread"),
            Self::Command { status, .. } => Code::new("command-failed").exiting(status.get()),
        }
    }
}

impl Capability for Run {
    type Provider = TimeProvider;
    const NAME: &'static str = "run";
    const DESCRIPTION: &'static str = "Run one shell script as a child, under the child's own \
        grants, and report its wall time, fuel and peak memory";
    const EFFECT: EffectKind = EffectKind::ReadOnly;
    const RISK: RiskLevel = RiskLevel::Low;
    type Input = RunInput;
    type Needs = Spawn;
    type Error = RunError;

    fn run(input: Self::Input, spawn: Self::Needs, out: &mut Stdout) -> Result<(), Self::Error> {
        let mut child = spawn
            .run(&input.script, ChildStdin::Inherit)
            .map_err(RunError::Spawn)?;
        let copied = io::copy(&mut child.stdout, out);
        let exit = child.wait();
        let report = report(&exit);
        if out.closed() {
            // The reader left early, as in `time COMMAND | head`. The SDK then exits 141 and drops
            // an error's text, so the line is written here.
            write_stderr(&report);
            return Ok(());
        }
        if let Err(cause) = copied {
            return Err(RunError::Output { cause, report });
        }
        match NonZeroU8::new(exit.status) {
            Some(status) => Err(RunError::Command { status, report }),
            None => {
                write_stderr(&report);
                Ok(())
            }
        }
    }
}

/// The SDK writes stderr only for an error, and `time` has a line for a success too.
fn write_stderr(report: &str) {
    let text = format!("{report}\n");
    #[cfg(target_arch = "wasm32")]
    dekopon_provider_sdk::export_bindings::dekopon::stdio::streams::write_stderr(&text);
    #[cfg(not(target_arch = "wasm32"))]
    eprint!("{text}");
}

/// What the gateway said about the child, if anything, then the line of numbers.
fn report(exit: &Exit) -> String {
    let mut text = exit.stderr.clone();
    if !text.is_empty() && !text.ends_with('\n') {
        text.push('\n');
    }
    let hundredths = (u128::from(exit.wall_micros) + 5_000) / 10_000;
    text.push_str(&format!(
        "real {}.{:02}s  fuel {}  peak {}",
        hundredths / 100,
        hundredths % 100,
        scaled(exit.fuel, 1000, 2, ["K", "M", "G"]),
        scaled(exit.peak_memory_bytes, 1024, 1, [" KiB", " MiB", " GiB"]),
    ));
    text
}

/// `value` in the first of `units` that keeps the printed number under `step`, else in the last.
/// Each unit is `step` times the one before, and the first is `step` itself.
fn scaled(value: u64, step: u128, places: u32, units: [&str; 3]) -> String {
    let one = 10_u128.pow(places);
    let in_unit = |power| (u128::from(value) * one + step.pow(power) / 2) / step.pow(power);
    let [small, medium, large] = units;
    let (amount, unit) = if in_unit(1) < step * one {
        (in_unit(1), small)
    } else if in_unit(2) < step * one {
        (in_unit(2), medium)
    } else {
        (in_unit(3), large)
    };
    let places = places as usize;
    format!("{}.{:0places$}{unit}", amount / one, amount % one)
}

#[allow(unsafe_code)]
mod export {
    dekopon_provider_sdk::export!(super::TimeProvider);
}

#[cfg(test)]
mod tests {
    use super::{Exit, report};

    #[test]
    fn numbers_round_and_change_unit_where_the_printed_value_would_reach_the_next() {
        for (wall_micros, fuel, peak_memory_bytes, line) in [
            (0, 0, 0, "real 0.00s  fuel 0.00K  peak 0.0 KiB"),
            (
                1_840_000,
                1_280_000_000,
                43_201_331,
                "real 1.84s  fuel 1.28G  peak 41.2 MiB",
            ),
            (
                4_999,
                999_994,
                1_048_524,
                "real 0.00s  fuel 999.99K  peak 1023.9 KiB",
            ),
            (
                5_000,
                999_995,
                1_048_525,
                "real 0.01s  fuel 1.00M  peak 1.0 MiB",
            ),
            (
                59_995_000,
                999_994_999,
                1_073_689_395,
                "real 60.00s  fuel 999.99M  peak 1023.9 MiB",
            ),
            (
                3_600_000_000,
                999_995_000,
                1_073_689_396,
                "real 3600.00s  fuel 1.00G  peak 1.0 GiB",
            ),
            (
                u64::MAX,
                u64::MAX,
                u64::MAX,
                "real 18446744073709.55s  fuel 18446744073.71G  peak 17179869184.0 GiB",
            ),
        ] {
            let exit = Exit {
                wall_micros,
                fuel,
                peak_memory_bytes,
                ..Exit::default()
            };
            assert_eq!(report(&exit), line);
        }
    }
}
