use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

const PACKAGE_ID: &str = "com.happywakey.happy_wakey";
const SIGNING_ENV: [&str; 4] = [
    "HAPPY_WAKEY_ANDROID_KEYSTORE_PATH",
    "HAPPY_WAKEY_ANDROID_KEYSTORE_PASSWORD",
    "HAPPY_WAKEY_ANDROID_KEY_ALIAS",
    "HAPPY_WAKEY_ANDROID_KEY_PASSWORD",
];
const WORKFLOW_SECRETS: [&str; 4] = [
    "HAPPY_WAKEY_ANDROID_KEYSTORE_BASE64",
    "HAPPY_WAKEY_ANDROID_KEYSTORE_PASSWORD",
    "HAPPY_WAKEY_ANDROID_KEY_ALIAS",
    "HAPPY_WAKEY_ANDROID_KEY_PASSWORD",
];

struct ContractFiles {
    gradle: String,
    gitignore: String,
    release_workflow: String,
    validate_workflow: String,
}

fn source_file(root: &Path, relative: &str) -> Result<String, String> {
    fs::read_to_string(root.join(relative))
        .map_err(|error| format!("cannot read {relative}: {error}"))
}

fn load_files(root: &Path) -> Result<ContractFiles, String> {
    Ok(ContractFiles {
        gradle: source_file(root, "android/app/build.gradle.kts")?,
        gitignore: source_file(root, "android/.gitignore")?,
        release_workflow: source_file(root, ".github/workflows/mobile-release.yml")?,
        validate_workflow: source_file(root, ".github/workflows/validate.yml")?,
    })
}

fn require(text: &str, marker: &str, source: &str) -> Result<(), String> {
    if text.contains(marker) {
        Ok(())
    } else {
        Err(format!("{source} is missing required marker: {marker}"))
    }
}

fn has_debug_release_signing(gradle: &str) -> bool {
    let normalized: String = gradle
        .chars()
        .filter(|character| !character.is_whitespace())
        .map(|character| if character == '\'' { '"' } else { character })
        .collect();
    normalized.contains("signingConfigs.getByName(\"debug\")")
}

fn unpinned_action_refs(workflow: &str) -> Vec<String> {
    workflow
        .lines()
        .filter_map(|line| {
            let line = line.trim_start();
            let line = line.strip_prefix("- ").unwrap_or(line);
            let value = line.strip_prefix("uses:")?.trim();
            let action = value.split_whitespace().next()?;
            let (_, reference) = action.split_once('@')?;
            let is_full_commit = reference.len() == 40
                && reference
                    .bytes()
                    .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte));
            (!is_full_commit).then(|| reference.to_owned())
        })
        .collect()
}

fn display_action_refs(values: &[String]) -> String {
    let items = values
        .iter()
        .map(|value| format!("'{value}'"))
        .collect::<Vec<_>>()
        .join(", ");
    format!("[{items}]")
}

fn validate(files: &ContractFiles) -> Result<(), String> {
    require(
        &files.gradle,
        &format!("applicationId = \"{PACKAGE_ID}\""),
        "android/app/build.gradle.kts",
    )?;
    require(
        &files.gradle,
        "releaseTaskRequested",
        "android/app/build.gradle.kts",
    )?;
    require(
        &files.gradle,
        "providers.environmentVariable(name).orNull.orEmpty()",
        "android/app/build.gradle.kts",
    )?;
    require(
        &files.gradle,
        "if (value.isBlank())",
        "android/app/build.gradle.kts",
    )?;
    require(
        &files.gradle,
        "keystoreFile.isFile",
        "android/app/build.gradle.kts",
    )?;
    require(
        &files.gradle,
        "create(\"release\")",
        "android/app/build.gradle.kts",
    )?;
    require(
        &files.gradle,
        "signingConfigs.getByName(\"release\")",
        "android/app/build.gradle.kts",
    )?;
    for name in SIGNING_ENV {
        require(&files.gradle, name, "android/app/build.gradle.kts")?;
    }
    if files
        .gradle
        .lines()
        .any(|line| line.contains("providers.environmentVariable(name)") && line.contains("trim()"))
    {
        return Err("release signing inputs must be preserved without trimming".into());
    }

    if has_debug_release_signing(&files.gradle) {
        return Err("release builds must never use the Android debug signing config".into());
    }

    for pattern in ["**/*.keystore", "**/*.jks", "**/*.p12", "**/*.pfx"] {
        require(&files.gitignore, pattern, "android/.gitignore")?;
    }

    require(
        &files.release_workflow,
        "workflow_dispatch:",
        ".github/workflows/mobile-release.yml",
    )?;
    require(
        &files.release_workflow,
        "permissions:\n  contents: read",
        ".github/workflows/mobile-release.yml",
    )?;
    require(
        &files.release_workflow,
        "environment: mobile-release",
        ".github/workflows/mobile-release.yml",
    )?;
    require(
        &files.release_workflow,
        "needs: [guards, quality]",
        ".github/workflows/mobile-release.yml",
    )?;
    require(
        &files.release_workflow,
        "persist-credentials: false",
        ".github/workflows/mobile-release.yml",
    )?;
    require(
        &files.release_workflow,
        "dart format --output=none --set-exit-if-changed .",
        ".github/workflows/mobile-release.yml",
    )?;
    require(
        &files.release_workflow,
        "flutter analyze --fatal-infos",
        ".github/workflows/mobile-release.yml",
    )?;
    require(
        &files.release_workflow,
        "flutter test",
        ".github/workflows/mobile-release.yml",
    )?;
    require(
        &files.release_workflow,
        "flutter build appbundle --release --no-pub",
        ".github/workflows/mobile-release.yml",
    )?;
    require(
        &files.release_workflow,
        "jarsigner -verify",
        ".github/workflows/mobile-release.yml",
    )?;
    require(
        &files.release_workflow,
        "git rev-parse HEAD",
        ".github/workflows/mobile-release.yml",
    )?;
    require(
        &files.release_workflow,
        "checksums.sha256",
        ".github/workflows/mobile-release.yml",
    )?;
    require(
        &files.release_workflow,
        "if-no-files-found: error",
        ".github/workflows/mobile-release.yml",
    )?;
    require(
        &files.release_workflow,
        "if: always()",
        ".github/workflows/mobile-release.yml",
    )?;
    for name in WORKFLOW_SECRETS {
        require(
            &files.release_workflow,
            name,
            ".github/workflows/mobile-release.yml",
        )?;
    }

    if files.release_workflow.contains("pull_request_target:") {
        return Err("the release workflow must not run in pull_request_target context".into());
    }

    let unpinned = unpinned_action_refs(&files.release_workflow);
    if !unpinned.is_empty() {
        return Err(format!(
            "release workflow actions must be pinned to full commits: {}",
            display_action_refs(&unpinned)
        ));
    }

    require(
        &files.validate_workflow,
        "command: flutter build apk --debug",
        ".github/workflows/validate.yml",
    )?;
    if files
        .validate_workflow
        .contains("command: flutter build apk --release")
    {
        return Err("untrusted validation jobs must not emit debug-signed release APKs".into());
    }

    Ok(())
}

fn repository_root() -> Result<PathBuf, String> {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .map(Path::to_path_buf)
        .ok_or_else(|| "cannot resolve repository root from Cargo manifest".into())
}

fn main() -> ExitCode {
    let result = repository_root()
        .and_then(|root| load_files(&root))
        .and_then(|files| validate(&files));

    match result {
        Ok(()) => {
            println!("Android release contract is fail-closed for {PACKAGE_ID}.");
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{ContractFiles, load_files, repository_root, validate};

    const GOLDEN_FAILURES: &str = include_str!("../tests/golden/release_contract_failures.txt");

    fn golden(index: usize) -> &'static str {
        GOLDEN_FAILURES
            .lines()
            .nth(index)
            .expect("golden case exists")
    }

    fn current_files() -> ContractFiles {
        load_files(&repository_root().expect("repository root resolves"))
            .expect("release contract files load")
    }

    #[test]
    fn current_main_contract_matches_success_golden() {
        let files = current_files();
        assert_eq!(
            validate(&files),
            Ok(()),
            "the checked-in release boundary must match the admitted contract"
        );
    }

    #[test]
    fn rejects_debug_certificate_fallback() {
        let mut files = current_files();
        files
            .gradle
            .push_str("\nrelease.signingConfig = signingConfigs.getByName('debug')\n");
        assert_eq!(validate(&files).unwrap_err(), golden(0));
    }

    #[test]
    fn rejects_missing_signing_inputs() {
        let mut files = current_files();
        files.gradle = files
            .gradle
            .replace("HAPPY_WAKEY_ANDROID_KEY_ALIAS", "REMOVED_KEY_ALIAS");
        assert_eq!(validate(&files).unwrap_err(), golden(1));
    }

    #[test]
    fn rejects_whitespace_normalization_of_signing_inputs() {
        let mut files = current_files();
        files.gradle.push_str(
            "\nval normalized = providers.environmentVariable(name).orNull?.trim().orEmpty()\n",
        );
        assert_eq!(validate(&files).unwrap_err(), golden(5));
    }

    #[test]
    fn rejects_unpinned_release_actions() {
        let mut files = current_files();
        files
            .release_workflow
            .push_str("\n      - uses: example/action@v1\n");
        assert_eq!(validate(&files).unwrap_err(), golden(2));
    }

    #[test]
    fn rejects_untrusted_release_trigger() {
        let mut files = current_files();
        files.release_workflow.push_str("\npull_request_target:\n");
        assert_eq!(validate(&files).unwrap_err(), golden(3));
    }

    #[test]
    fn rejects_release_artifact_from_untrusted_validation() {
        let mut files = current_files();
        files
            .validate_workflow
            .push_str("\n      command: flutter build apk --release\n");
        assert_eq!(validate(&files).unwrap_err(), golden(4));
    }
}
