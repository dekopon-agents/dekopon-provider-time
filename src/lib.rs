use dekopon_provider_sdk::provider::{Capability, Proposal, Provider, Stdout, Usage};
use dekopon_provider_sdk::{EffectKind, RiskLevel};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::convert::Infallible;

pub struct TimeProvider;

/// The SDK needs at least one capability. No command line proposes this one.
pub struct Noop;

#[derive(Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct NoopInput {}

#[derive(clap::Parser)]
#[command(name = "time", version, about = "This command does nothing yet")]
pub struct Args {}

impl Provider for TimeProvider {
    const ID: &'static str = "time";
    const COMMAND_WORDS: &'static [&'static str] = &["time"];
    const DESCRIPTION: &'static str =
        "Runs a command and reports its wall time, fuel and peak memory. Does nothing yet";
    type Args = Args;
    type Capabilities = (Noop,);

    fn propose(Args {}: Self::Args, _stdin_piped: bool) -> Result<Proposal<Self>, Usage> {
        Err(Usage::new("time does nothing yet"))
    }
}

impl Capability for Noop {
    type Provider = TimeProvider;
    const NAME: &'static str = "noop";
    const DESCRIPTION: &'static str = "Does nothing";
    const EFFECT: EffectKind = EffectKind::ReadOnly;
    const RISK: RiskLevel = RiskLevel::Low;
    type Input = NoopInput;
    type Needs = ();
    type Error = Infallible;

    fn run(_input: Self::Input, _needs: Self::Needs, _out: &mut Stdout) -> Result<(), Self::Error> {
        Ok(())
    }
}

#[allow(unsafe_code)]
mod export {
    dekopon_provider_sdk::export!(super::TimeProvider);
}
