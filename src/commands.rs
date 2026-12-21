//! Interactive commands backed by the installed man-db tools.

use std::error::Error;
use std::process::Command;

fn run_command(program: &str, args: &[&str]) -> Result<String, Box<dyn Error>> {
    let output = Command::new(program)
        .args(args)
        .env("MANWIDTH", "88")
        .env("GROFF_NO_SGR", "1")
        .output()?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!("{program} failed ({}): {}", output.status, stderr.trim()).into());
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

fn safe_identifier(value: &str) -> bool {
    !value.is_empty()
        && value
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.' | '+'))
}

pub(crate) fn doctor() -> Result<(), Box<dyn Error>> {
    println!("manrag stage-0 diagnostics");
    println!(
        "Platform: {} / {}",
        std::env::consts::OS,
        std::env::consts::ARCH
    );
    for program in ["man", "apropos", "manpath"] {
        match run_command(program, &["--version"]) {
            Ok(version) => println!(
                "[ok] {program}: {}",
                version.lines().next().unwrap_or("available")
            ),
            Err(err) => return Err(format!("[missing] {program}: {err}").into()),
        }
    }
    let paths = run_command("manpath", &[])?;
    println!("MANPATH: {}", paths.trim());
    println!("Stage 0 ready. Full-text indexing, retrieval and local LLM integration come next.");
    Ok(())
}

pub(crate) fn page(name: &str, section: Option<&str>) -> Result<(), Box<dyn Error>> {
    if !safe_identifier(name) {
        return Err("page name must be a nonempty ASCII command/page identifier".into());
    }
    if let Some(s) = section {
        if !safe_identifier(s) {
            return Err("section must be a nonempty ASCII identifier (e.g. 1, 3p)".into());
        }
    }
    // Never use a shell; all user-supplied values are argv elements after `--`.
    let mut args = vec!["-P", "cat", "--"];
    if let Some(s) = section {
        args.push(s);
    }
    args.push(name);
    print!("{}", run_command("man", &args)?);
    Ok(())
}

pub(crate) fn find(query: &str) -> Result<(), Box<dyn Error>> {
    if query.trim().is_empty() {
        return Err("search pattern must not be empty".into());
    }
    // apropos is metadata-based; full-text BM25 indexing is a later milestone.
    print!("{}", run_command("apropos", &["--", query])?);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::safe_identifier;

    #[test]
    fn accepts_normal_manpage_names() {
        assert!(safe_identifier("ls"));
        assert!(safe_identifier("git-commit"));
        assert!(safe_identifier("systemd.exec"));
        assert!(safe_identifier("3p"));
    }

    #[test]
    fn rejects_empty_and_malicious_arguments() {
        assert!(!safe_identifier(""));
        assert!(!safe_identifier("; rm -rf ~"));
        assert!(!safe_identifier("--help;id"));
        assert!(!safe_identifier("../../etc/passwd"));
    }
}
