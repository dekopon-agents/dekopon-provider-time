#![allow(clippy::expect_used, clippy::panic)]

use dekopon_provider_sdk::CommandRunOutcome;
use dekopon_provider_sdk::provider::command;
use dekopon_provider_sdk_testkit::{
    ChildInput, ChildScript, ComponentOutput, ConformanceError, Harness, Run, conformance,
};
use dekopon_time_provider::TimeProvider;
use std::{ffi::OsString, process::Command, time::Duration};

const LINE: &str = "real 0.05s  fuel 1.28G  peak 41.2 MiB\n";

fn component() -> OsString {
    std::env::var_os("DEKOPON_PROVIDER_COMPONENT")
        .expect("DEKOPON_PROVIDER_COMPONENT must point at a freshly built component")
}

fn outcome(argv: &[&str]) -> CommandRunOutcome {
    let argv: Vec<String> = argv.iter().map(|&word| word.to_owned()).collect();
    command::<TimeProvider>(&argv, false)
}

/// The script `time ARGV` asks the gateway to run.
fn script(argv: &[&str]) -> String {
    let CommandRunOutcome::Proposed { input, .. } = outcome(argv) else {
        panic!("{argv:?} proposed nothing");
    };
    input["script"].as_str().expect("a script").to_owned()
}

/// Runs `time ARGV` as the built component on the broker host, whose child answers as `child` says
/// and costs what `LINE` shows.
fn time(
    argv: &[&str],
    child: ChildScript,
    setup: impl FnOnce(Run<TimeProvider>) -> Run<TimeProvider>,
) -> ComponentOutput {
    let CommandRunOutcome::Proposed {
        capability, input, ..
    } = outcome(argv)
    else {
        panic!("{argv:?} proposed nothing");
    };
    let run = Harness::<TimeProvider>::get(component()).child(ChildScript {
        runs_for: Duration::from_millis(50),
        fuel: 1_280_000_000,
        peak_memory_bytes: 43_201_331,
        calls: 1,
        ..child
    });
    setup(run)
        .call(&capability.to_string(), input)
        .expect("the component runs")
}

#[test]
fn the_built_component_conforms() -> Result<(), ConformanceError> {
    conformance::<TimeProvider>(component())
}

#[test]
fn output_passes_through_and_the_line_follows_on_stderr() {
    let child = ChildScript {
        script: "'echo' 'hi'".to_owned(),
        stdout: b"hi\n".to_vec(),
        ..ChildScript::default()
    };
    let output = time(&["echo", "hi"], child, |run| run);
    assert_eq!(output.stdout, b"hi\n");
    assert_eq!(output.stderr, LINE);
    assert_eq!(output.status, 0);
}

#[test]
fn a_failing_command_keeps_its_output_and_status_and_gets_the_line() {
    let child = ChildScript {
        script: "echo so far; exit 3".to_owned(),
        status: 3,
        stdout: b"so far\n".to_vec(),
        ..ChildScript::default()
    };
    let output = time(&["echo so far; exit 3"], child, |run| run);
    assert_eq!(output.stdout, b"so far\n");
    assert_eq!(output.stderr, LINE);
    assert_eq!(output.status, 3);
}

#[test]
fn a_refused_command_reads_as_it_does_without_time() {
    let refusal = "dekopon-shell: gh: requires capability gh.pr-list, which is not granted in \
                   this session\n";
    let child = ChildScript {
        script: "'gh' 'pr' 'list'".to_owned(),
        status: 127,
        stdout: refusal.into(),
        ..ChildScript::default()
    };
    let output = time(&["gh", "pr", "list"], child, |run| run);
    assert_eq!(output.stdout, refusal.as_bytes());
    assert_eq!(output.stderr, LINE);
    assert_eq!(output.status, 127);
}

#[test]
fn what_the_gateway_says_about_the_child_comes_before_the_line() {
    let note = "dekopon-shell: child output truncated, dropped 9 bytes";
    for (status, stderr) in [(0, note.to_owned()), (3, format!("{note}\n"))] {
        let child = ChildScript {
            script: "rg x".to_owned(),
            status,
            stderr,
            ..ChildScript::default()
        };
        let output = time(&["rg x"], child, |run| run);
        assert_eq!(output.stderr, format!("{note}\n{LINE}"));
        assert_eq!(output.status, status);
    }
}

#[test]
fn stdin_reaches_the_command_and_long_binary_output_comes_back_whole() {
    let bytes: Vec<u8> = (0..=u8::MAX).cycle().take(1024 * 1024 + 7).collect();
    let child = ChildScript {
        script: "fs cat big.json | head".to_owned(),
        stdout: bytes.clone(),
        ..ChildScript::default()
    };
    let output = time(&["fs cat big.json | head"], child, |run| {
        run.stdin("piped in")
    });
    assert_eq!(
        output.children[0].stdin,
        ChildInput::Inherit(b"piped in".to_vec())
    );
    assert!(output.stdout == bytes, "the output changed on its way");
    assert_eq!(output.stderr, LINE);
}

#[test]
fn a_reader_that_leaves_early_still_gets_the_line() {
    for status in [0, 3] {
        let child = ChildScript {
            script: "rg x".to_owned(),
            status,
            stdout: vec![b'x'; 1024 * 1024],
            ..ChildScript::default()
        };
        let output = time(&["rg x"], child, |run| run.close_stdout_after(10));
        assert_eq!(output.stdout, b"xxxxxxxxxx");
        assert_eq!(output.stderr, LINE);
        assert_eq!(output.status, 141);
    }
}

#[test]
fn several_arguments_reach_the_command_exactly_as_given() {
    let shell = |script: &str| {
        let output = Command::new("sh").args(["-c", script]).output();
        String::from_utf8(output.expect("sh runs").stdout).expect("UTF-8")
    };
    assert_eq!(
        script(&["printf", r"%s\n", "a b", "it's"]),
        r"'printf' '%s\n' 'a b' 'it'\''s'"
    );
    // A real shell reads the quoting back.
    assert_eq!(
        shell(&script(&["printf", r"%s\n", "a b", "it's"])),
        "a b\nit's\n"
    );
    assert_eq!(
        shell(&script(&[
            "printf", "<%s>", "", "'", "$HOME", "`id`", "a\\", "\"", "*", ";", "x\ny", "é",
        ])),
        "<><'><$HOME><`id`><a\\><\"><*><;><x\ny><é>"
    );
}

#[test]
fn an_attached_file_stays_a_bare_word_so_the_shell_hands_it_over() {
    assert_eq!(
        script(&["heic", "--format", "auto", "chat-asset:3", "chat-asset:12"]),
        "'heic' '--format' 'auto' chat-asset:3 chat-asset:12"
    );
    for text in [
        "chat-asset:3;id",
        "chat-asset:$n",
        "chat-asset:3 4",
        "--image=chat-asset:3",
    ] {
        assert_eq!(script(&["asset", text]), format!("'asset' '{text}'"));
    }
}

#[test]
fn options_after_the_command_are_the_commands() {
    for (argv, expected) in [
        (&["git", "--help"][..], "'git' '--help'"),
        (&["rg", "-n", "--", "-x"], "'rg' '-n' '--' '-x'"),
        (&["--", "rg", "-V"], "'rg' '-V'"),
    ] {
        assert_eq!(script(argv), expected);
    }
}

#[test]
fn time_alone_is_a_usage_error_that_shows_the_help() {
    let CommandRunOutcome::Rendered {
        stdout,
        stderr,
        status,
    } = outcome(&[])
    else {
        panic!("time alone ran something");
    };
    assert_eq!((stdout.as_str(), status), ("", 2));
    assert!(stderr.contains("time 'fs cat big.json | head'"), "{stderr}");
    assert!(!stderr.contains("[help truncated]"), "{stderr}");
}
