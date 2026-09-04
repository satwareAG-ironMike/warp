use super::*;

/// Locks in [`Harness::config_name`] / [`Harness::from_config_name`] as a true inverse pair
/// for every variant that maps to a real, server-recognized harness. If a new variant is
/// added without a matching `from_config_name` arm, this round-trip test will fail.
#[test]
fn harness_config_name_round_trips_for_known_variants() {
    for harness in [
        Harness::Oz,
        Harness::Claude,
        Harness::OpenCode,
        Harness::Gemini,
        Harness::Codex,
    ] {
        assert_eq!(
            Harness::from_config_name(harness.config_name()),
            Some(harness),
            "round-trip failed for {harness:?}",
        );
    }
}

#[test]
fn harness_from_config_name_returns_none_for_unrecognized() {
    assert_eq!(Harness::from_config_name(""), None);
    assert_eq!(Harness::from_config_name("not-a-real-harness"), None);
}

#[test]
fn harness_from_config_name_round_trips_unknown() {
    assert_eq!(
        Harness::from_config_name(Harness::Unknown.config_name()),
        Some(Harness::Unknown),
    );
}

#[test]
fn provider_flags_parse() {
    use clap::Parser as _;

    let args = crate::Args::try_parse_from([
        "warp",
        "agent",
        "run",
        "-p",
        "hi",
        "--local-only",
        "--provider-endpoint",
        "http://localhost:8080/v1",
        "--provider-api-key-env",
        "LOCAL_LLM_KEY",
        "--provider-model",
        "qwen3-35b-a3b",
    ])
    .unwrap();

    let Some(crate::Command::CommandLine(boxed_cmd)) = args.command else {
        panic!("Expected a CLI command");
    };
    let crate::CliCommand::Agent(AgentCommand::Run(run_args)) = boxed_cmd.as_ref() else {
        panic!("Expected `warp agent run`");
    };

    assert_eq!(
        run_args.provider_endpoint.as_deref(),
        Some("http://localhost:8080/v1")
    );
    assert_eq!(
        run_args.provider_api_key_env.as_deref(),
        Some("LOCAL_LLM_KEY")
    );
    assert_eq!(run_args.provider_model.as_deref(), Some("qwen3-35b-a3b"));
    assert!(run_args.has_provider_direct_config());
    assert!(run_args.validate_provider_args(true).is_ok());
    // Client-direct without local-only mode would risk cloud egress; rejected.
    assert!(run_args.validate_provider_args(false).is_err());
    // Partial config without an endpoint is rejected.
    let args = crate::Args::try_parse_from([
        "warp",
        "agent",
        "run",
        "-p",
        "hi",
        "--local-only",
        "--provider-model",
        "qwen3-35b-a3b",
    ])
    .unwrap();
    let Some(crate::Command::CommandLine(boxed_cmd)) = args.command else {
        panic!("Expected a CLI command");
    };
    let crate::CliCommand::Agent(AgentCommand::Run(run_args)) = boxed_cmd.as_ref() else {
        panic!("Expected `warp agent run`");
    };
    assert!(run_args.validate_provider_args(true).is_err());
}
