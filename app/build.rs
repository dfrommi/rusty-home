use arch_lint::{Session, report};

fn main() -> anyhow::Result<()> {
    println!("cargo::rerun-if-changed=src");
    println!("cargo::rerun-if-changed=arch-lint.toml");

    // Run only our declarative rules, not arch-lint's built-in preset.
    let session = Session::from_config_path(".", "arch-lint.toml")?.with_rules(vec![]);
    let threshold = session.fail_on();
    let result = session.run()?;
    if result.has_violations_at(threshold) {
        anyhow::bail!("{}", report::render(&result, Default::default())?);
    }
    Ok(())
}
