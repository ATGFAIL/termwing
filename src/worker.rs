//! Optional Linux worker for a minimal service root. The calling process
//! must be a fresh child, before executing the user's shell.
use landlock::{
    ABI, Access, AccessFs, CompatLevel, Compatible, PathBeneath, PathFd, Ruleset, RulesetAttr,
    RulesetCreatedAttr, RulesetStatus,
};
use std::{env, os::unix::process::CommandExt, path::Path, process::Command};

pub fn shell() -> Result<(), Box<dyn std::error::Error>> {
    let abi = ABI::V1;
    let all = AccessFs::from_all(abi);
    let mut rules = Ruleset::default()
        .set_compatibility(CompatLevel::HardRequirement)
        .handle_access(all)?
        .create()?
        .add_rule(PathBeneath::new(PathFd::new(".")?, all))?;
    if let Some(home) = env::var_os("HOME") {
        if Path::new(&home).canonicalize()? != env::current_dir()? {
            rules = rules.add_rule(PathBeneath::new(PathFd::new(&home)?, all))?;
        }
    }
    for path in ["/bin", "/usr", "/lib", "/lib64", "/etc"] {
        if Path::new(path).exists() {
            rules = rules.add_rule(PathBeneath::new(
                PathFd::new(path)?,
                AccessFs::from_read(abi),
            ))?;
        }
    }
    let status = rules
        .add_rule(PathBeneath::new(
            PathFd::new("/dev/null")?,
            AccessFs::ReadFile | AccessFs::WriteFile,
        ))?
        .restrict_self()?;
    if status.ruleset != RulesetStatus::FullyEnforced {
        return Err("Landlock ABI 1 required for guarded shell".into());
    }
    Err(Command::new("/bin/sh")
        .args(env::args_os().skip(2))
        .exec()
        .into())
}
