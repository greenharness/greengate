//! The dependency audits, end to end: warn on a branch push, refuse a
//! `v*` tag push carrying known vulnerabilities, never block when the
//! tool is missing. Fake audit tools on a prepended PATH give each test
//! total control of output and exit code — the checks' verdicts come from
//! parsing, and parsing is what these pin.
#![cfg(unix)]

use crate::common;
use common::Repo;

use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::process::Stdio;

/// A directory of fake tools, prepended to PATH for one invocation.
fn shim(r: &Repo, name: &str, body: &str) {
    let dir = r.path(".git/toolshims");
    std::fs::create_dir_all(&dir).expect("mkdir");
    let p = dir.join(name);
    std::fs::write(&p, format!("#!/bin/sh\n{body}")).expect("write");
    std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).expect("chmod");
}

/// Run ONE audit check with a single pushed ref, fake tools first on PATH.
fn push_check(r: &Repo, check: &str, remote_ref: &str) -> (i32, String) {
    push_check_in(r, check, remote_ref, None)
}

/// As [`push_check`], with the run's temp directory pointed at `scratch_dir`.
fn push_check_in(
    r: &Repo,
    check: &str,
    remote_ref: &str,
    scratch_dir: Option<&std::path::Path>,
) -> (i32, String) {
    push_check_with(r, check, remote_ref, scratch_dir, &[])
}

/// As [`push_check_in`], with extra environment variables set last.
fn push_check_with(
    r: &Repo,
    check: &str,
    remote_ref: &str,
    scratch_dir: Option<&std::path::Path>,
    envs: &[(&str, &str)],
) -> (i32, String) {
    push_check_at(r, check, remote_ref, scratch_dir, envs, &"a".repeat(40))
}

/// As [`push_check_with`], the ref pointing at `oid` (a real object, for a
/// check that reads the pushed commit).
fn push_check_at(
    r: &Repo,
    check: &str,
    remote_ref: &str,
    scratch_dir: Option<&std::path::Path>,
    envs: &[(&str, &str)],
    oid: &str,
) -> (i32, String) {
    push_check_refs(r, check, scratch_dir, envs, &[(remote_ref, oid)])
}

/// As [`push_check_at`], for a push of several `(remote ref, oid)` pairs.
fn push_check_refs(
    r: &Repo,
    check: &str,
    scratch_dir: Option<&std::path::Path>,
    envs: &[(&str, &str)],
    refs: &[(&str, &str)],
) -> (i32, String) {
    push_check_refs_from(r, &r.dir, check, scratch_dir, envs, refs)
}

/// As [`push_check_refs`], run from `cwd` (a subdirectory of the checkout).
fn push_check_refs_from(
    r: &Repo,
    cwd: &std::path::Path,
    check: &str,
    scratch_dir: Option<&std::path::Path>,
    envs: &[(&str, &str)],
    refs: &[(&str, &str)],
) -> (i32, String) {
    let line: String = refs
        .iter()
        .map(|(remote_ref, oid)| format!("{remote_ref} {oid} {remote_ref} {}\n", "0".repeat(40)))
        .collect();
    let path = format!(
        "{}:{}",
        r.path(".git/toolshims").display(),
        std::env::var("PATH").unwrap_or_default()
    );
    let mut command = crate::common::amont_cmd();
    if let Some(scratch_dir) = scratch_dir {
        command.env("TMPDIR", scratch_dir);
    }
    for (var, value) in envs {
        command.env(var, value);
    }
    let mut child = command
        .arg("--hooks-dir")
        .arg(r.path(".git/hooks"))
        .arg(check)
        .current_dir(cwd)
        .env("PATH", path)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn");
    child
        .stdin
        .as_mut()
        .unwrap()
        .write_all(line.as_bytes())
        .unwrap();
    let out = child.wait_with_output().expect("wait");
    (
        out.status.code().unwrap_or(-1),
        format!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        ),
    )
}

/// A fake `cargo`: `audit` reports RUSTSEC-2025-0001 against `bad`, and
/// `tree -i bad` over the shipped edges (normal,build) prints `shipped` —
/// a local crate line like `app v0.1.0 (/repo/app)` reaches it, an empty
/// string means nothing that ships does. Any other `tree` sees the dev edge.
fn cargo_reaching(shipped: &str) -> String {
    // Real cargo, for a crate only a dev edge reaches: exit 0 and
    // "warning: nothing to print." The tree is asked about `bad@1.0.0`,
    // the version cargo audit reported.
    let answer = if shipped.is_empty() {
        "echo 'warning: nothing to print.' >&2; exit 0".to_string()
    } else {
        format!("printf 'bad v1.0.0\\n%s\\n' '{shipped}'; exit 0")
    };
    format!(
        "case \"$1\" in\n\
         audit) echo 'Crate: bad'; echo 'Version: 1.0.0'; echo 'ID: RUSTSEC-2025-0001'; echo 'error: 1 vulnerability found'; exit 1;;\n\
         tree) case \"$*\" in\n\
           *bad@1.0.0*normal,build*) {answer};;\n\
           *normal,build*) echo 'error: package ID specification is ambiguous' >&2; exit 101;;\n\
           *) printf 'bad v1.0.0\\n└── devtool v0.1.0 (/repo/devtool)\\n'; exit 0;;\n\
         esac;;\n\
         esac\nexit 0"
    )
}

/// A repository that has opted every audit in: each audit runs only where
/// its lockfile is tracked, so the fixture carries all four. Content is
/// irrelevant — the fake tools on PATH decide, and parsing is what these
/// tests pin.
fn repo() -> Repo {
    let r = bare_repo();
    for lockfile in [
        "Cargo.lock",
        "package-lock.json",
        "go.sum",
        "requirements.txt",
    ] {
        r.stage(lockfile, "# fixture\n");
    }
    r.commit("chore: opt every audit in");
    r
}

/// No lockfile at all: what a repository in some other language looks like
/// to the audits.
fn bare_repo() -> Repo {
    let r = Repo::new();
    r.stage("a.txt", "x\n");
    r.commit("chore: base");
    r
}

/// The point of the whole design: the same finding is a warning on a
/// branch and a refusal on a release.
#[test]
fn vulnerabilities_warn_on_a_branch_and_refuse_a_v_tag() {
    let r = repo();
    shim(&r, "cargo-audit", "exit 0"); // exists, so the check proceeds
    shim(&r, "cargo", &cargo_reaching("app v0.1.0 (/repo/app)"));

    let (code, out) = push_check(&r, "pre-push-audit-rust", "refs/heads/feat/x");
    assert_eq!(code, 0, "a branch push must not block: {out}");
    assert!(out.contains("will BLOCK a v* tag push"), "{out}");
    assert!(
        out.contains("audit-rust: this list is the whole tree; a tag judges only what ships"),
        "{out}"
    );
    assert!(out.contains("RUSTSEC-2025-0001"), "{out}");

    let (code, out) = push_check(&r, "pre-push-audit-rust", "refs/tags/v1.0.0");
    assert_ne!(code, 0, "a release does not ship with these: {out}");
    assert!(out.contains("does not ship"), "{out}");
}

/// A delete publishes nothing, so a push that only deletes a `v*` tag is no
/// release: it is never refused, whatever waiver file the working
/// tree holds (f285). The same findings refuse the push that creates the tag.
#[test]
fn a_tag_delete_passes_whatever_the_working_tree_holds() {
    let r = repo();
    shim(&r, "cargo-audit", "exit 0");
    shim(&r, "cargo", &cargo_reaching("app v0.1.0 (/repo/app)"));
    let null_oid = "0".repeat(40);
    for waivers in [
        None,
        Some("RUSTSEC-2025-0001 2999-01-01 void: past the 90-day cap\n"),
        Some("garbage\n"),
    ] {
        if let Some(text) = waivers {
            std::fs::write(r.path(".greengate-audit-waivers"), text).unwrap();
        }
        let (code, out) = push_check_at(
            &r,
            "pre-push-audit-rust",
            "refs/tags/v1.0.0",
            None, // default scratch dir
            &[],  // no extra env
            &null_oid,
        );
        assert_eq!(code, 0, "a tag delete must not be refused: {out}");
        assert!(!out.contains("waivers read from"), "{out}");
    }
    // The tag-creating push is judged on the vulnerability alone.
    std::fs::remove_file(r.path(".greengate-audit-waivers")).unwrap();
    let (code, out) = push_check(&r, "pre-push-audit-rust", "refs/tags/v1.0.0");
    assert_ne!(code, 0, "creating the tag is still judged: {out}");
}

/// A tag that merely starts with the letter v is not a release.
#[test]
fn a_vendor_tag_is_not_a_release() {
    let r = repo();
    shim(&r, "cargo-audit", "exit 0");
    shim(&r, "cargo", "echo 'ID: RUSTSEC-2025-0002'\nexit 1");
    let (code, out) = push_check(&r, "pre-push-audit-rust", "refs/tags/vendor-drop");
    assert_eq!(code, 0, "{out}");
}

/// Clean trees pass a release push, and say so.
#[test]
fn a_clean_tree_passes_a_tag_push() {
    let r = repo();
    shim(&r, "cargo-audit", "exit 0");
    shim(&r, "cargo", "echo 'ok, 312 crates checked'\nexit 0");
    let (code, out) = push_check(&r, "pre-push-audit-rust", "refs/tags/v2.0.0");
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("no known vulnerabilities"), "{out}");
}

/// Warning-class advisories never block, even on a release — the tree
/// carries unmaintained crates today and a gate nothing passes gets
/// deleted.
#[test]
fn warning_class_advisories_do_not_block_a_release() {
    let r = repo();
    shim(&r, "cargo-audit", "exit 0");
    shim(
        &r,
        "cargo",
        "echo 'warning: unmaintained RUSTSEC-2024-0436 paste'\nexit 0",
    );
    let (code, out) = push_check(&r, "pre-push-audit-rust", "refs/tags/v3.0.0");
    assert_eq!(code, 0, "{out}");
    assert!(
        out.contains("RUSTSEC-2024-0436"),
        "named, not hidden: {out}"
    );
}

/// A missing tool is loud and non-blocking — the offline case must not
/// teach --no-verify.
#[test]
fn a_missing_audit_tool_warns_and_never_blocks() {
    // No shims at all: cargo-audit absent from the fake dir. The lockfile
    // opts the audit in but is not one cargo-audit can read, so that on a
    // machine with a REAL cargo-audit on PATH — which the shim dir cannot
    // hide — the check takes the could-not-check path instead. Both
    // phrasings honour the same contract this test pins: loud, and never
    // blocking.
    let r = bare_repo();
    r.stage("Cargo.lock", "this is not a lockfile\n");
    r.commit("chore: unreadable lockfile");
    std::fs::create_dir_all(r.path(".git/toolshims")).unwrap();
    let (code, out) = push_check(&r, "pre-push-audit-rust", "refs/tags/v1.0.0");
    assert_eq!(code, 0, "{out}");
    assert!(
        out.contains("did NOT run") || out.contains("could not run") || out.contains("NOT checked"),
        "{out}"
    );
}

/// npm's summary line decides, both ways.
#[test]
fn npm_audit_summary_decides_both_ways() {
    let r = repo();
    shim(
        &r,
        "npm",
        "echo 'found 3 vulnerabilities (1 moderate, 2 high)'\nexit 1",
    );
    let (code, out) = push_check(&r, "pre-push-audit-js", "refs/tags/v1.0.0");
    assert_ne!(code, 0, "{out}");
    assert!(out.contains("found 3 vulnerabilities"), "{out}");

    // npm 7+ dropped the verb — the summary every current npm prints. Until
    // the parser learned it, a real finding read as "could not complete"
    // and a v* tag shipped over it: the audit check was fail-open exactly
    // when it had something to say.
    shim(
        &r,
        "npm",
        "echo '17 vulnerabilities (8 moderate, 9 high)'\nexit 1",
    );
    let (code, out) = push_check(&r, "pre-push-audit-js", "refs/tags/v1.0.0");
    assert_ne!(code, 0, "{out}");
    assert!(out.contains("17 vulnerabilities"), "{out}");
    assert!(!out.contains("could not complete"), "{out}");

    shim(&r, "npm", "echo 'found 0 vulnerabilities'\nexit 0");
    let (code, out) = push_check(&r, "pre-push-audit-js", "refs/tags/v1.0.0");
    assert_eq!(code, 0, "{out}");
}

/// govulncheck's GO- ids decide; the exit code says whether the analysed
/// code is affected or the finding is informational.
#[test]
fn govulncheck_ids_decide_both_ways() {
    let r = repo();
    shim(
        &r,
        "govulncheck",
        "echo 'Vulnerability #1: GO-2022-0969'\nexit 3",
    );
    let (code, out) = push_check(&r, "pre-push-audit-go", "refs/tags/v1.0.0");
    assert_ne!(code, 0, "{out}");
    assert!(out.contains("GO-2022-0969"), "{out}");

    shim(
        &r,
        "govulncheck",
        "echo 'No vulnerabilities found.'\nexit 0",
    );
    let (code, out) = push_check(&r, "pre-push-audit-go", "refs/tags/v1.0.0");
    assert_eq!(code, 0, "{out}");

    // Informational — the module is vulnerable, the code never calls it:
    // named, never blocking, even on a release tag.
    shim(
        &r,
        "govulncheck",
        "echo '=== Informational ==='\necho 'Vulnerability #1: GO-2023-1840'\nexit 0",
    );
    let (code, out) = push_check(&r, "pre-push-audit-go", "refs/tags/v1.0.0");
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("GO-2023-1840"), "{out}");
}

/// pip-audit's closing sentence decides.
#[test]
fn pip_audit_sentence_decides() {
    let r = repo();
    // The pip-style path: a requirements file is what gets audited.
    std::fs::write(r.path("requirements.txt"), "requests==2.0.0\n").expect("write");
    shim(
        &r,
        "pip-audit",
        "echo 'Found 2 known vulnerabilities in 1 package'\nexit 1",
    );
    let (code, out) = push_check(&r, "pre-push-audit-python", "refs/tags/v1.0.0");
    assert_ne!(code, 0, "{out}");

    shim(
        &r,
        "pip-audit",
        "echo 'No known vulnerabilities found'\nexit 0",
    );
    let (code, out) = push_check(&r, "pre-push-audit-python", "refs/tags/v1.0.0");
    assert_eq!(code, 0, "{out}");
}

/// A pip-compiled requirements.txt (every pin hashed) is audited without a
/// resolve, and the packages pip-audit skips are named. Resolving it on the
/// host failed on a pin with no wheel there (torch 2.14.0+cpu on Intel
/// macOS), so the file was reported NOT checked on every push (decisions
/// f108). A file without hashes still resolves.
#[test]
fn a_hashed_requirements_file_is_audited_without_a_resolve() {
    let r = repo();
    let hashed =
        "six==1.16.0 \\\n    --hash=sha256:aaaa\ntorch==2.14.0+cpu \\\n    --hash=sha256:bbbb\n";
    std::fs::write(r.path("requirements.txt"), hashed).expect("write");
    let shim_body = r#"case " $* " in
  *" --no-deps --disable-pip "*) ;;
  *) echo "ERROR: resolved: $*" >&2; exit 1 ;;
esac
echo 'No known vulnerabilities found'
echo 'Name  Skip Reason'
echo '----- -----------'
echo 'torch Dependency not found on PyPI and could not be audited: torch (2.14.0+cpu)'
exit 0"#;
    shim(&r, "pip-audit", shim_body);
    let (code, out) = push_check(&r, "pre-push-audit-python", "refs/tags/v1.0.0");
    assert_eq!(code, 0, "{out}");
    assert!(!out.contains("resolved:"), "{out}");
    assert!(
        out.contains("1 private/non-PyPI package skipped (torch)"),
        "{out}"
    );

    // Every pin skipped: nothing was audited, which is never clean.
    std::fs::write(
        r.path("requirements.txt"),
        "torch==2.14.0+cpu \\\n    --hash=sha256:bbbb\n",
    )
    .expect("write");
    let (_, out) = push_check(&r, "pre-push-audit-python", "refs/heads/feat/x");
    assert!(out.contains("NOT checked"), "{out}");

    // `==` pins without hashes name the top level only: they resolve.
    std::fs::write(r.path("requirements.txt"), "six==1.16.0\n").expect("write");
    let (_, out) = push_check(&r, "pre-push-audit-python", "refs/heads/feat/x");
    assert!(out.contains("resolved: -r requirements.txt"), "{out}");
}

/// A universal compile (`uv pip compile --universal`): hashed, with markers,
/// and two versions of one name. jinja2 is pinned for Linux only, off this
/// host on a Mac; numpy's 2.1.0 lands in the second batch.
const MARKED: &str = "\
jinja2==2.10 ; sys_platform == 'linux' \\
    --hash=sha256:aaaa
numpy==1.26.4 ; python_version == '3.9' \\
    --hash=sha256:bbbb
numpy==2.1.0 ; python_version == '3.12' \\
    --hash=sha256:cccc
";

/// A fake pip-audit as 2.10.1 behaves: it refuses a resolve and a name pinned
/// twice, drops every pin of an input holding a marker (as the real one
/// drops an off-host pin), sleeps on an input holding `sleep_on`, and reports
/// jinja2 2.10's rows (captured from pip-audit 2.10.1) and any `vulnerable`
/// pin. Every input it reads goes to `.git/recorded`.
fn marked_pip_audit(r: &Repo, sleep_on: &str, vulnerable: &str) {
    let record = r.path(".git/recorded");
    let _ = std::fs::remove_file(&record); // best effort: no record yet is the usual case
    shim(
        r,
        "pip-audit",
        &format!(
            r#"nd=0; di=0; rf=; prev=
for a in "$@"; do
  case "$a" in --no-deps) nd=1;; --disable-pip) di=1;; esac
  [ "$prev" = -r ] && rf=$a
  prev=$a
done
if [ $nd = 1 ] && [ $di = 1 ] && [ -n "$rf" ]; then :; else echo "ERROR: resolved: $*" >&2; [ -n '{sleep_on}' ] && sleep 4; exit 1; fi
cat "$rf" >> {record}
dup=$(sed 's/[=;].*//' "$rf" | sort | uniq -d)
if [ -n "$dup" ]; then echo "ERROR:pip_audit._cli:package $dup has duplicate requirements" >&2; exit 1; fi
if grep -q ';' "$rf"; then echo 'No known vulnerabilities found'; exit 0; fi
if [ -n '{sleep_on}' ] && grep -q '^{sleep_on}$' "$rf"; then sleep 4; fi
found=0
grep -q '^jinja2==2.10$' "$rf" && found=1
[ -n '{vulnerable}' ] && grep -q '^{vulnerable}$' "$rf" && found=2
if [ $found = 0 ]; then echo 'No known vulnerabilities found'; exit 0; fi
echo 'Found 2 known vulnerabilities in 1 package' >&2
echo 'Name   Version ID              Fix Versions'
echo '------ ------- --------------- ------------'
if [ $found = 1 ]; then
  echo 'jinja2 2.10    PYSEC-2019-217  2.10.1'
  echo 'jinja2 2.10    PYSEC-2021-66   2.11.3'
else
  echo 'numpy  2.1.0   PYSEC-2099-1    2.1.1'
  echo 'numpy  2.1.0   PYSEC-2099-2    2.1.2'
fi
exit 1"#,
            record = record.display()
        ),
    );
}

/// A hashed file with markers is audited without a resolve, every
/// platform's pin included: under `--no-deps` pip-audit drops a pin whose
/// marker this host does not match, so `jinja2==2.10 ; sys_platform ==
/// 'linux'` read clean on a Mac (decisions f118).
#[test]
fn a_hashed_file_with_markers_audits_every_platforms_pin() {
    let r = repo();
    std::fs::write(r.path("requirements.txt"), MARKED).expect("write");
    marked_pip_audit(&r, "", "");
    let (code, out) = push_check(&r, "pre-push-audit-python", "refs/tags/v1.0.0");
    assert_ne!(
        code, 0,
        "an off-host vulnerable pin must refuse the tag: {out}"
    );
    assert!(out.contains("PYSEC-2019-217"), "{out}");
    assert!(!out.contains("resolved:"), "{out}");
    assert!(
        out.contains("audit-python: audited requirements.txt (3 package versions, 0 skipped)"),
        "{out}"
    );
    let sent = recorded(&r);
    let mut pins: Vec<&str> = sent.lines().collect();
    pins.sort_unstable();
    assert_eq!(
        pins,
        ["jinja2==2.10", "numpy==1.26.4", "numpy==2.1.0"],
        "every pin once, markers and hashes stripped: {sent}"
    );

    // The only finding is in the last batch, after a clean one.
    std::fs::write(
        r.path("requirements.txt"),
        MARKED.replace("jinja2==2.10", "jinja2==3.1.6"),
    )
    .expect("write");
    marked_pip_audit(&r, "", "numpy==2.1.0");
    let (code, out) = push_check(&r, "pre-push-audit-python", "refs/tags/v1.0.0");
    assert_ne!(code, 0, "{out}");
    assert!(out.contains("PYSEC-2099-1"), "{out}");
}

/// A batch that times out keeps what the earlier batches found: the tag is
/// still refused, the directory is named NOT fully checked, and no waiver
/// passes a release whose every pin was not audited.
#[test]
fn a_marked_batch_that_times_out_keeps_the_findings_and_is_never_waived() {
    let r = repo();
    r.git(&["config", "greengate.timeout", "2"]);
    std::fs::write(r.path("requirements.txt"), MARKED).expect("write");
    marked_pip_audit(&r, "numpy==2.1.0", "");
    let (code, out) = push_check(&r, "pre-push-audit-python", "refs/tags/v1.0.0");
    assert_ne!(code, 0, "{out}");
    assert!(out.contains("PYSEC-2019-217"), "{out}");
    assert!(
        out.contains("timed out; unaudited versions remain — NOT fully checked"),
        "{out}"
    );

    let until = date_in(30);
    r.write(
        ".greengate-audit-waivers",
        &format!(
            "PYSEC-2019-217 {until} jinja2 linux only\nPYSEC-2021-66 {until} jinja2 linux only\n"
        ),
    );
    let (code, out) = push_check(&r, "pre-push-audit-python", "refs/tags/v1.0.0");
    assert_ne!(code, 0, "a waiver never covers an unaudited batch: {out}");

    // The same waiver passes once every batch answers: the refusal above
    // is the gap's, not the waiver's.
    marked_pip_audit(&r, "", "");
    let (code, out) = push_check(&r, "pre-push-audit-python", "refs/tags/v1.0.0");
    assert_eq!(code, 0, "{out}");
}

/// A directory whose audit times out is named NOT checked, and the
/// findings of the other directories still refuse the tag.
#[test]
fn a_timed_out_directory_does_not_drop_another_directorys_findings() {
    let r = repo();
    r.stage("sub/requirements.txt", "six==1.16.0\n");
    r.commit("chore: a second requirements file");
    r.git(&["config", "greengate.timeout", "2"]);
    std::fs::write(r.path("requirements.txt"), MARKED).expect("write");
    // `sub` resolves, and the shim sleeps on any resolve.
    marked_pip_audit(&r, "resolve", "");
    let (code, out) = push_check(&r, "pre-push-audit-python", "refs/tags/v1.0.0");
    assert_ne!(code, 0, "{out}");
    assert!(out.contains("PYSEC-2019-217"), "{out}");
    assert!(out.contains("sub (timed out)"), "{out}");
    assert!(out.contains("NOT checked there"), "{out}");

    let until = date_in(30);
    r.write(
        ".greengate-audit-waivers",
        &format!("PYSEC-2019-217 {until} linux only\nPYSEC-2021-66 {until} linux only\n"),
    );
    let (code, out) = push_check(&r, "pre-push-audit-python", "refs/tags/v1.0.0");
    assert_ne!(
        code, 0,
        "a waiver never covers a directory that timed out: {out}"
    );
}

/// The "K skipped" count is per pin: numpy pinned at two versions with only
/// 2.1.0 skipped is one skipped pin, not two (decisions f143).
#[test]
fn a_name_pinned_twice_with_one_version_skipped_counts_one() {
    let r = repo();
    std::fs::write(r.path("requirements.txt"), MARKED).expect("write");
    shim(
        &r,
        "pip-audit",
        r#"prev=; rf=
for a in "$@"; do [ "$prev" = -r ] && rf=$a; prev=$a; done
if grep -q '^numpy==2.1.0$' "$rf"; then
  echo 'No known vulnerabilities found'
  echo 'Name  Skip Reason'
  echo '----- -----------'
  echo 'numpy Dependency not found on PyPI and could not be audited: numpy (2.1.0)'
  exit 0
fi
echo 'No known vulnerabilities found'
exit 0"#,
    );
    let (_, out) = push_check(&r, "pre-push-audit-python", "refs/tags/v1.0.0");
    assert!(
        out.contains("audit-python: audited requirements.txt (2 package versions, 1 skipped)"),
        "{out}"
    );
}

/// Every marked directory draws on one time budget: a directory reached
/// after it is spent is named NOT checked, and its tool never runs.
#[test]
fn directories_share_one_budget_and_the_unreached_one_is_named() {
    let r = repo();
    r.stage("sub/requirements.txt", "six==1.16.0\n");
    r.commit("chore: a second requirements file");
    r.git(&["config", "greengate.timeout", "2"]);
    std::fs::write(r.path("requirements.txt"), MARKED).expect("write");
    // The root's last batch sleeps past the budget; `sub` would resolve, and
    // the shim would sleep on that too, so a started `sub` reads "timed out".
    marked_pip_audit(&r, "numpy==2.1.0", "");
    let (code, out) = push_check(&r, "pre-push-audit-python", "refs/tags/v1.0.0");
    assert_ne!(code, 0, "{out}");
    assert!(out.contains("sub (out of time)"), "{out}");
    assert!(!out.contains("sub (timed out)"), "{out}");
    assert!(out.contains("NOT checked there"), "{out}");
    assert!(!recorded(&r).contains("six"), "sub was never started");
}

/// A temp directory that cannot be written leaves the marked file
/// unaudited, and says why and what to do.
#[test]
fn a_marked_file_with_no_private_directory_says_why() {
    let r = repo();
    std::fs::write(r.path("requirements.txt"), MARKED).expect("write");
    marked_pip_audit(&r, "", "");
    let scratch_dir = scratch_tmp(&r);
    std::fs::set_permissions(&scratch_dir, std::fs::Permissions::from_mode(0o500)).expect("chmod");
    let (code, out) = push_check_in(
        &r,
        "pre-push-audit-python",
        "refs/heads/feat/x",
        Some(&scratch_dir),
    );
    std::fs::set_permissions(&scratch_dir, std::fs::Permissions::from_mode(0o700))
        .expect("chmod back");
    assert_eq!(code, 0, "a branch push never blocks: {out}");
    assert!(out.contains("no private directory"), "{out}");
    assert!(
        out.contains("Next: check that $TMPDIR is writable"),
        "{out}"
    );
    assert!(out.contains("NOT checked"), "{out}");
    assert!(!out.contains("audited requirements.txt"), "{out}");
}

/// A uv project has no `requirements.txt` — it has a venv. Before this, the
/// check looked only for the file, found none, and reported "the audit did
/// NOT run" on every push forever; a whole fleet of Python repositories was
/// in that state with nobody told. Driven through the real binary, so the
/// argv it builds is what is being pinned.
#[test]
fn a_uv_project_audits_its_venv_not_a_missing_requirements_file() {
    let r = bare_repo();
    r.stage("pyproject.toml", "[project]\nname = \"x\"\n");
    r.commit("chore: uv project");
    std::fs::create_dir_all(r.path(".venv/lib/python3.13/site-packages/requests-2.0.0.dist-info"))
        .expect("mkdir");
    // The shim proves the tool was actually invoked: it only speaks when
    // asked about the installed pins (-r), so reaching this output means the
    // venv route was taken rather than the requirements one.
    shim(
        &r,
        "pip-audit",
        "case \"$*\" in *-r*) echo 'Found 3 known vulnerabilities in 2 packages'; exit 1;; \
         *) echo 'wrong invocation: '\"$*\"; exit 2;; esac",
    );
    let (code, out) = push_check(&r, "pre-push-audit-python", "refs/tags/v1.0.0");
    assert_ne!(code, 0, "a release must refuse a vulnerable tree: {out}");
    assert!(
        out.contains("Found 3 known vulnerabilities"),
        "the tool's own sentence should decide: {out}"
    );

    // A Python project with neither a requirements file nor a venv to
    // audit: it still says so rather than inventing one.
    let bare = bare_repo();
    bare.stage("pyproject.toml", "[project]\nname = \"x\"\n");
    bare.commit("chore: uv project, no venv");
    shim(
        &bare,
        "pip-audit",
        "echo 'No known vulnerabilities found'\nexit 0",
    );
    let (code, out) = push_check(&bare, "pre-push-audit-python", "refs/tags/v1.0.0");
    assert_eq!(code, 0, "unavailable never blocks: {out}");
    assert!(
        out.contains("did NOT run"),
        "silence would be the bug this fixes: {out}"
    );
}

/// The registry calls an audit "inert here — needs go.sum" in a repository
/// without one; the push gate used to run it anyway, find govulncheck
/// missing, and warn on every push that it "could not run". A repository
/// in another language is not an audit that could not run: it is nothing
/// to audit, and nothing is said.
#[test]
fn an_audit_whose_lockfile_the_repository_lacks_is_silent_not_could_not_run() {
    let r = bare_repo();
    r.stage("Cargo.lock", "# only rust here\n");
    r.commit("chore: rust only");
    // Every tool present and vulnerable-by-default: if any of the three
    // foreign audits ran, it would say so loudly.
    for tool in ["govulncheck", "npm", "pnpm", "pip-audit"] {
        shim(
            &r,
            tool,
            "echo 'Vulnerability #1: GO-2024-0001 found 9 vulnerabilities'; exit 1",
        );
    }
    shim(
        &r,
        "cargo-audit",
        "echo 'Success No vulnerable packages found'; exit 0",
    );
    shim(
        &r,
        "cargo",
        "echo 'Success No vulnerable packages found'; exit 0",
    );
    for check in [
        "pre-push-audit-go",
        "pre-push-audit-js",
        "pre-push-audit-python",
    ] {
        let (code, out) = push_check(&r, check, "refs/tags/v1.0.0");
        assert_eq!(code, 0, "{check}: inert never blocks: {out}");
        assert!(
            !out.contains("could not run")
                && !out.contains("did NOT run")
                && !out.contains("NOT checked")
                && !out.contains("vulnerabilit"),
            "{check} has no lockfile here and should say nothing: {out}"
        );
    }
    // The one audit the repository DID opt into still runs.
    let (code, out) = push_check(&r, "pre-push-audit-rust", "refs/tags/v1.0.0");
    assert_eq!(code, 0, "{out}");
    assert!(
        !out.contains("could not run") && !out.contains("did NOT run"),
        "audit-rust has its lockfile and a tool: {out}"
    );
}

/// npm resolves a project from its own directory. A repository whose
/// packages live in subdirectories has no lockfile at the root, so the one
/// root-level `npm audit` answered ENOLOCK and the check said "could not
/// complete" — a tree with 17 real vulnerabilities (cluster-vision's web/)
/// was never audited. Each lockfile's directory is audited, and a finding
/// in any of them decides.
#[test]
fn audit_js_runs_in_every_lockfile_directory() {
    let r = bare_repo();
    r.stage("web/package-lock.json", "{}\n");
    r.stage("mcp/package-lock.json", "{}\n");
    r.commit("chore: two npm projects, none at the root");

    // The fake npm answers by the directory it runs in, and refuses the
    // root like the real one (no lockfile there).
    shim(
        &r,
        "npm",
        r#"case "$PWD" in
  */web) echo '17 vulnerabilities (8 moderate, 9 high)'; exit 1 ;;
  */mcp) echo 'found 0 vulnerabilities'; exit 0 ;;
  *) echo 'npm error code ENOLOCK' >&2; exit 1 ;;
esac"#,
    );
    let (code, out) = push_check(&r, "pre-push-audit-js", "refs/tags/v1.0.0");
    assert_ne!(
        code, 0,
        "a v* tag must not ship over web/'s findings: {out}"
    );
    assert!(out.contains("web: 17 vulnerabilities"), "{out}");
    assert!(!out.contains("could not complete"), "{out}");

    shim(
        &r,
        "npm",
        r#"case "$PWD" in
  */web|*/mcp) echo 'found 0 vulnerabilities'; exit 0 ;;
  *) echo 'npm error code ENOLOCK' >&2; exit 1 ;;
esac"#,
    );
    let (code, out) = push_check(&r, "pre-push-audit-js", "refs/tags/v1.0.0");
    assert_eq!(code, 0, "{out}");
    assert!(!out.contains("could not complete"), "{out}");
}

/// The same bug, still live for Rust (amont#305): a repository whose only
/// `Cargo.lock` is in a subdirectory — a Tauri app's `apps/ui/src-tauri` —
/// was audited at the root, where cargo-audit exits 2 ("entity not found"),
/// and the check said "could not complete" with no reason, over a tree that
/// carried 19 known vulnerabilities.
#[test]
fn audit_rust_runs_in_every_lockfile_directory() {
    let r = bare_repo();
    r.stage("apps/ui/src-tauri/Cargo.lock", "# fixture\n");
    r.commit("chore: a nested cargo project, none at the root");
    shim(&r, "cargo-audit", "exit 0");
    shim(
        &r,
        "cargo",
        r#"case "$1" in
  audit) case "$PWD" in
    */src-tauri) echo 'Crate: bad'; echo 'Version: 1.0.0'; echo 'ID: RUSTSEC-2025-0001'; echo 'error: 1 vulnerability found'; exit 1 ;;
    *) echo 'error: I/O operation failed: entity not found' >&2; exit 2 ;;
  esac ;;
  tree) printf 'bad v1.0.0\n└── app v0.1.0 (/repo/app)\n'; exit 0 ;;
esac
exit 0"#,
    );
    let (code, out) = push_check(&r, "pre-push-audit-rust", "refs/heads/feat/x");
    assert_eq!(code, 0, "a branch push must not block: {out}");
    assert!(
        out.contains("apps/ui/src-tauri: RUSTSEC-2025-0001"),
        "{out}"
    );
    assert!(!out.contains("could not complete"), "{out}");

    let (code, out) = push_check(&r, "pre-push-audit-rust", "refs/tags/v1.0.0");
    assert_ne!(
        code, 0,
        "a v* tag must not ship over the nested findings: {out}"
    );
}

/// Go and Python had the same root-only runner.
#[test]
fn audit_go_and_python_run_in_every_lockfile_directory() {
    let r = bare_repo();
    r.stage("svc/go.sum", "# fixture\n");
    r.stage("tools/requirements.txt", "# fixture\n");
    r.commit("chore: a nested go module and python project");
    shim(
        &r,
        "govulncheck",
        r#"case "$PWD" in
  */svc) echo 'Vulnerability #1: GO-2025-0001'; echo 'Your code is affected by 1 vulnerability'; exit 3 ;;
  *) echo 'go: no go.mod file found' >&2; exit 1 ;;
esac"#,
    );
    let (_, out) = push_check(&r, "pre-push-audit-go", "refs/heads/feat/x");
    assert!(out.contains("svc: GO-2025-0001"), "{out}");
    assert!(!out.contains("could not complete"), "{out}");

    shim(
        &r,
        "pip-audit",
        r#"case "$PWD" in
  */tools) echo 'Found 1 known vulnerability in 1 package'; echo 'Name Version ID Fix Versions'; echo 'jinja2 2.0 PYSEC-2025-1 3.0'; exit 1 ;;
  *) echo 'ERROR: requirements.txt not found' >&2; exit 1 ;;
esac"#,
    );
    let (_, out) = push_check(&r, "pre-push-audit-python", "refs/heads/feat/x");
    assert!(out.contains("tools: Found 1 known vulnerability"), "{out}");
    assert!(!out.contains("could not complete"), "{out}");
}

/// f140: a tools module (a `tool` directive, no package) answered "no
/// packages matched" to `./...`, so audit-go never completed in the four
/// operators and cluster-vision. Its tools are audited through the `tool`
/// pattern, and since tools do not ship, their findings are dev-only: a
/// `v*` tag goes through them, never through the root's.
#[test]
fn audit_go_audits_a_tools_module_through_the_tool_pattern() {
    let r = bare_repo();
    r.stage("go.mod", "module op\n\ngo 1.27\ntoolchain go1.27.4\n");
    r.stage("go.sum", "# fixture\n");
    r.stage("main.go", "package main\n");
    r.stage(
        "tools/go.mod",
        "module tools\n\ngo 1.27\n\ntool golang.org/x/tools/gopls\n",
    );
    r.stage("tools/go.sum", "# fixture\n");
    r.commit("chore: a module and its tools module");
    let log = r.path(".git/govulncheck.log");
    const ROOT_CLEAN: &str = "echo 'No vulnerabilities found.'; exit 0";
    const ROOT_AFFECTED: &str =
        "echo 'Vulnerability #1: GO-2025-0002'; echo 'Your code is affected by 1 vulnerability'; exit 3";
    let body = |root: &str| {
        format!(
            r#"echo "${{PWD##*/}} $*" >> '{log}'
case "$PWD:$*" in
  */tools:tool) echo 'Vulnerability #1: GO-2025-0001'; echo 'Your code is affected by 1 vulnerability'; exit 3 ;;
  */tools:*) echo 'govulncheck: no packages matched the provided patterns' >&2; exit 1 ;;
  *:./...) {root} ;;
  *) echo "unexpected: $*" >&2; exit 1 ;;
esac"#,
            log = log.display()
        )
    };
    shim(&r, "govulncheck", &body(ROOT_CLEAN));
    let (code, out) = push_check(&r, "pre-push-audit-go", "refs/tags/v1.0.0");
    assert_eq!(code, 0, "a tool's finding must not stop a release: {out}");
    assert!(!out.contains("could not complete"), "{out}");
    assert!(
        out.contains("does not ship — not blocking: tools (govulncheck tool): GO-2025-0001"),
        "{out}"
    );
    let ran = std::fs::read_to_string(&log).unwrap();
    assert!(ran.lines().any(|l| l == "tools tool"), "{ran}");
    assert!(
        ran.lines()
            .any(|l| l.ends_with(" ./...") && !l.starts_with("tools ")),
        "{ran}"
    );

    // A branch push: the same warning, and nothing more.
    let (code, out) = push_check(&r, "pre-push-audit-go", "refs/heads/feat/x");
    assert_eq!(code, 0, "{out}");
    assert!(
        out.contains("tools (govulncheck tool): GO-2025-0001"),
        "{out}"
    );
    assert!(!out.contains("could not complete"), "{out}");

    shim(&r, "govulncheck", &body(ROOT_AFFECTED));
    let (code, out) = push_check(&r, "pre-push-audit-go", "refs/tags/v1.0.0");
    assert_ne!(
        code, 0,
        "the root's finding still blocks the release: {out}"
    );
    assert!(out.contains("GO-2025-0002"), "{out}");
    assert!(
        out.contains("tools (govulncheck tool): GO-2025-0001"),
        "{out}"
    );
}

/// "Could not complete" says why: the tool's own last error line.
#[test]
fn an_audit_that_cannot_answer_names_the_tools_error() {
    let r = bare_repo();
    r.stage("Cargo.lock", "# fixture\n");
    r.commit("chore: a cargo project");
    shim(&r, "cargo-audit", "exit 0");
    shim(
        &r,
        "cargo",
        "echo 'Fetching advisory database'; echo 'error: failed to fetch advisory database: network unreachable' >&2; exit 1",
    );
    let (code, out) = push_check(&r, "pre-push-audit-rust", "refs/heads/feat/x");
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("could not complete"), "{out}");
    assert!(
        out.contains("failed to fetch advisory database: network unreachable"),
        "the reason must be printed: {out}"
    );
}

/// A pnpm workspace has no package-lock.json, so audit-js — which only knew
/// npm — never audited it and said nothing: one such tree carried 28
/// vulnerable versions, two critical, release after release. pnpm audits
/// its own lockfile; its summary decides, both ways.
#[test]
fn audit_js_audits_a_pnpm_workspace() {
    let r = bare_repo();
    r.stage("pnpm-lock.yaml", "lockfileVersion: '9.0'\n");
    r.commit("chore: a pnpm workspace");
    // npm must not be asked: there is no package-lock.json.
    shim(&r, "npm", "echo 'npm must not run here' >&2; exit 1");
    shim(
        &r,
        "pnpm",
        "echo '107 vulnerabilities found'\necho 'Severity: 6 low | 45 moderate | 54 high | 2 critical'\nexit 1",
    );

    let (code, out) = push_check(&r, "pre-push-audit-js", "refs/heads/feat/x");
    assert_eq!(code, 0, "a branch push must not block: {out}");
    assert!(out.contains("will BLOCK a v* tag push"), "{out}");
    assert!(
        out.contains(".: 107 vulnerabilities found (6 low | 45 moderate | 54 high | 2 critical)"),
        "{out}"
    );
    assert!(!out.contains("npm must not run"), "{out}");

    let (code, out) = push_check(&r, "pre-push-audit-js", "refs/tags/v1.0.0");
    assert_ne!(code, 0, "a release does not ship with these: {out}");

    shim(&r, "pnpm", "echo 'No known vulnerabilities found'\nexit 0");
    let (code, out) = push_check(&r, "pre-push-audit-js", "refs/tags/v1.0.0");
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("no known vulnerabilities"), "{out}");
}

/// Both package managers in one repository: each lockfile's directory is
/// audited by its own tool, and a finding in either decides.
#[test]
fn audit_js_audits_npm_and_pnpm_projects_side_by_side() {
    let r = bare_repo();
    r.stage("pnpm-lock.yaml", "lockfileVersion: '9.0'\n");
    r.stage("spike/package-lock.json", "{}\n");
    r.commit("chore: a pnpm workspace with an npm spike");
    shim(&r, "pnpm", "echo 'No known vulnerabilities found'\nexit 0");
    shim(
        &r,
        "npm",
        r#"case "$PWD" in
  */spike) echo '1 vulnerability (1 high)'; exit 1 ;;
  *) echo 'npm error code ENOLOCK' >&2; exit 1 ;;
esac"#,
    );
    let (code, out) = push_check(&r, "pre-push-audit-js", "refs/tags/v1.0.0");
    assert_ne!(code, 0, "the npm spike's finding still decides: {out}");
    assert!(out.contains("spike: 1 vulnerability (1 high)"), "{out}");
}

/// pnpm answers for the workspace it finds above a directory: a standalone
/// project with its own pnpm-lock.yaml inside a workspace (a spike) was
/// reported with the WORKSPACE ROOT's findings under its own name. Such a
/// project is audited with --ignore-workspace; the workspace root — which
/// tracks pnpm-workspace.yaml — is audited as the workspace, members and all.
#[test]
fn a_nested_pnpm_project_is_audited_on_its_own_lockfile() {
    let r = bare_repo();
    r.stage("pnpm-workspace.yaml", "packages:\n  - apps/*\n");
    r.stage("pnpm-lock.yaml", "lockfileVersion: '9.0'\n");
    r.stage("spikes/s3/pnpm-lock.yaml", "lockfileVersion: '9.0'\n");
    r.commit("chore: a workspace with a standalone spike");
    // The fake pnpm answers like the real one: without --ignore-workspace it
    // reports the workspace, wherever it runs.
    shim(
        &r,
        "pnpm",
        r#"case "$*" in
  *--ignore-workspace*) case "$PWD" in
      */spikes/s3) echo '1 vulnerabilities found'; echo 'Severity: 1 moderate'; exit 1 ;;
      *) echo 'root audited with --ignore-workspace' >&2; exit 2 ;;
    esac ;;
  *) echo '107 vulnerabilities found'; echo 'Severity: 2 critical'; exit 1 ;;
esac"#,
    );
    let (_, out) = push_check(&r, "pre-push-audit-js", "refs/heads/feat/x");
    assert!(
        out.contains(".: 107 vulnerabilities found (2 critical)"),
        "the root is audited as the workspace: {out}"
    );
    assert!(
        out.contains("spikes/s3: 1 vulnerabilities found (1 moderate)"),
        "the spike reads its own lockfile: {out}"
    );
    assert!(!out.contains("spikes/s3: 107"), "{out}");
    assert!(
        !out.contains("root audited with --ignore-workspace"),
        "{out}"
    );
}

/// A release blocks on what it SHIPS. A finding only in the dev tree — the
/// registry builder's ts-morph pulling an unpatched `braces` — is named, but
/// nobody installing the package installs it, so the tag goes out.
#[test]
fn a_release_is_not_blocked_by_dev_only_findings() {
    let r = bare_repo();
    r.stage("pnpm-lock.yaml", "lockfileVersion: '9.0'\n");
    r.commit("chore: a pnpm workspace");
    shim(
        &r,
        "pnpm",
        "case \" $* \" in *' --prod '*) echo 'No known vulnerabilities found'; exit 0;; esac\n\
         echo '5 vulnerabilities found'\necho 'Severity: 4 moderate | 1 high'\nexit 1",
    );
    let (code, out) = push_check(&r, "pre-push-audit-js", "refs/tags/v4.3.0");
    assert_eq!(
        code, 0,
        "dev-only findings must not refuse a release: {out}"
    );
    assert!(out.contains("only in development dependencies"), "{out}");
    assert!(out.contains("5 vulnerabilities found"), "{out}");
}

/// What ships still blocks, and the refusal shows the production audit.
#[test]
fn a_release_is_blocked_by_shipped_findings() {
    let r = bare_repo();
    r.stage("pnpm-lock.yaml", "lockfileVersion: '9.0'\n");
    r.commit("chore: a pnpm workspace");
    shim(
        &r,
        "pnpm",
        "case \" $* \" in *' --prod '*) echo '1 vulnerabilities found'; echo 'Severity: 1 high'; exit 1;; esac\n\
         echo '5 vulnerabilities found'\necho 'Severity: 4 moderate | 1 high'\nexit 1",
    );
    let (code, out) = push_check(&r, "pre-push-audit-js", "refs/tags/v4.3.0");
    assert_ne!(code, 0, "a shipped vulnerability refuses the tag: {out}");
    assert!(out.contains("1 vulnerabilities found (1 high)"), "{out}");
    assert!(out.contains("audit --prod"), "{out}");
}

/// A production re-audit that cannot answer is not a pass: the full
/// finding still blocks.
#[test]
fn a_release_whose_prod_audit_cannot_answer_still_blocks() {
    let r = bare_repo();
    r.stage("pnpm-lock.yaml", "lockfileVersion: '9.0'\n");
    r.commit("chore: a pnpm workspace");
    shim(
        &r,
        "pnpm",
        "case \" $* \" in *' --prod '*) echo 'ERR_PNPM_AUDIT_BAD_RESPONSE' >&2; exit 1;; esac\n\
         echo '5 vulnerabilities found'\necho 'Severity: 4 moderate | 1 high'\nexit 1",
    );
    let (code, out) = push_check(&r, "pre-push-audit-js", "refs/tags/v4.3.0");
    assert_ne!(code, 0, "an unknown is not a pass: {out}");
    assert!(
        out.contains(
            "audit-js: could not audit production dependencies in .; judged the whole tree"
        ),
        "{out}"
    );
    // A branch push keeps the whole-tree finding too, and says why.
    let (code, out) = push_check(&r, "pre-push-audit-js", "refs/heads/feat/x");
    assert_eq!(code, 0, "{out}");
    assert!(
        out.contains("could not audit production dependencies"),
        "{out}"
    );
    assert!(out.contains("will BLOCK a v* tag push"), "{out}");
}

/// npm takes `--omit=dev` for the same question.
#[test]
fn an_npm_release_audits_what_it_ships() {
    let r = bare_repo();
    r.stage("package-lock.json", "{}\n");
    r.commit("chore: an npm project");
    shim(
        &r,
        "npm",
        "case \" $* \" in *' --omit=dev '*) echo 'found 0 vulnerabilities'; exit 0;; esac\n\
         echo '2 vulnerabilities (1 moderate, 1 high)'\nexit 1",
    );
    let (code, out) = push_check(&r, "pre-push-audit-js", "refs/tags/v1.0.0");
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("only in development dependencies"), "{out}");

    // A branch push judges the same split (f189): dev-only, no "will BLOCK".
    let (code, out) = push_check(&r, "pre-push-audit-js", "refs/heads/feat/x");
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("only in development dependencies"), "{out}");
    assert!(!out.contains("will BLOCK"), "{out}");
}

/// Rust: a crate only a dev-dependency reaches does not refuse a release.
#[test]
fn a_rust_release_is_not_blocked_by_a_dev_only_crate() {
    let r = repo();
    shim(&r, "cargo-audit", "exit 0");
    shim(&r, "cargo", &cargo_reaching(""));
    let (code, out) = push_check(&r, "pre-push-audit-rust", "refs/tags/v1.0.0");
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("only in development dependencies"), "{out}");
    assert!(out.contains("RUSTSEC-2025-0001"), "{out}");
}

/// Python: a vulnerable package outside `uv export --no-dev` is dev-only.
#[test]
fn a_python_release_is_audited_on_what_uv_ships() {
    let r = bare_repo();
    r.stage("pyproject.toml", "[project]\nname = 'app'\n");
    r.stage("uv.lock", "version = 1\n");
    r.commit("chore: a uv project");
    std::fs::create_dir_all(
        r.path(".venv/lib/python3.12/site-packages/pytest_cov-4.0.0.dist-info"),
    )
    .unwrap();
    let table = "echo 'Name    Version ID                  Fix Versions'\n\
                 echo '------- ------- ------------------- ------------'\n\
                 echo 'pytest_cov 4.0.0 GHSA-aaaa-bbbb-cccc 4.1.0'\n\
                 echo 'Found 1 known vulnerability in 1 package'\nexit 1";
    shim(&r, "pip-audit", table);
    shim(
        &r,
        "uv",
        "echo 'requests==2.32.3'\necho '    # via app'\nexit 0",
    );
    let (code, out) = push_check(&r, "pre-push-audit-python", "refs/tags/v1.0.0");
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("only in development dependencies"), "{out}");
    assert!(out.contains("pytest-cov"), "{out}");

    // The same package in the production set refuses the tag.
    shim(&r, "uv", "echo 'pytest-cov==4.0.0'\nexit 0");
    let (code, out) = push_check(&r, "pre-push-audit-python", "refs/tags/v1.0.0");
    assert_ne!(code, 0, "{out}");

    // No uv to ask: an unknown is not a pass.
    std::fs::remove_file(r.path(".git/toolshims/uv")).unwrap();
    let (code, out) = push_check(&r, "pre-push-audit-python", "refs/tags/v1.0.0");
    assert_ne!(code, 0, "{out}");
}

/// Go is audited on what ships already: no `-test`, so test-only code and
/// its imports are never counted.
#[test]
fn go_is_audited_without_test_code() {
    let r = repo();
    shim(
        &r,
        "govulncheck",
        "case \" $* \" in *' -test '*) echo 'must not audit tests'; exit 3;; esac\necho 'No vulnerabilities found.'\nexit 0",
    );
    let (code, out) = push_check(&r, "pre-push-audit-go", "refs/tags/v1.0.0");
    assert_eq!(code, 0, "{out}");
    assert!(!out.contains("must not audit tests"), "{out}");
}

/// `YYYY-MM-DD`, `offset` days from today (UTC) — Hinnant's civil_from_days.
fn date_in(offset: i64) -> String {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs() as i64
        / 86_400;
    let z = now + offset + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02}")
}

/// A pnpm workspace whose PRODUCTION audit names one GHSA advisory.
fn shipped_braces_repo(waivers: Option<String>) -> Repo {
    shipped_braces_repo_files(waivers.map(|w| (".greengate-audit-waivers", w)).into_iter())
}

/// The same, with waiver files under whatever names the test gives.
fn shipped_braces_repo_files<'a>(files: impl Iterator<Item = (&'a str, String)>) -> Repo {
    let r = bare_repo();
    r.stage("pnpm-lock.yaml", "lockfileVersion: '9.0'\n");
    for (name, w) in files {
        r.stage(name, &w);
    }
    r.commit("chore: a pnpm workspace");
    shim(
        &r,
        "pnpm",
        "echo '│ More info │ https://github.com/advisories/GHSA-3gc7-fjrx-p6mg │'\n\
         echo '1 vulnerabilities found'\necho 'Severity: 1 high'\nexit 1",
    );
    r
}

/// An unfixable shipped advisory passes a release under a dated, reasoned
/// waiver — and the push says so.
#[test]
fn a_waived_advisory_ships_until_its_waiver_expires() {
    let r = shipped_braces_repo(Some(format!(
        "# id expires reason\nGHSA-3gc7-fjrx-p6mg {} braces via react-strict-dom; no patched version\n",
        date_in(30)
    )));
    let (code, out) = push_check(&r, "pre-push-audit-js", "refs/tags/v4.3.0");
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("under a reviewed waiver"), "{out}");
    assert!(out.contains("GHSA-3gc7-fjrx-p6mg until"), "{out}");
    assert!(
        out.contains("(.greengate-audit-waivers)"),
        "the file read is quoted: {out}"
    );
}

/// A repository that only has the pre-4.3 file still waives, and the message
/// quotes the file it read. Fails without the fallback read.
#[test]
fn a_waivers_file_under_the_old_name_still_waives() {
    let old = format!("GHSA-3gc7-fjrx-p6mg {} braces; no patch\n", date_in(30));
    let r = shipped_braces_repo_files([(".amont-audit-waivers", old)].into_iter());
    let (code, out) = push_check(&r, "pre-push-audit-js", "refs/tags/v4.3.0");
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("(.amont-audit-waivers)"), "{out}");
}

/// With both files the new one wins and the old one is ignored, with a
/// warning naming it: an expired new file refuses the release even though
/// the old one is valid.
#[test]
fn with_both_waiver_files_the_new_one_wins() {
    let valid = format!("GHSA-3gc7-fjrx-p6mg {} braces; no patch\n", date_in(30));
    let expired = format!("GHSA-3gc7-fjrx-p6mg {} braces; no patch\n", date_in(-1));
    let r = shipped_braces_repo_files(
        [
            (".greengate-audit-waivers", expired),
            (".amont-audit-waivers", valid),
        ]
        .into_iter(),
    );
    let (code, out) = push_check(&r, "pre-push-audit-js", "refs/tags/v4.3.0");
    assert_ne!(code, 0, "{out}");
    assert!(out.contains("expired on"), "{out}");
    assert!(
        out.contains(".amont-audit-waivers is ignored"),
        "the old file is named: {out}"
    );
}

/// Expired, or waiving some other advisory: the tag is refused, and why.
#[test]
fn an_expired_or_unrelated_waiver_refuses_the_release() {
    let r = shipped_braces_repo(Some(format!(
        "GHSA-3gc7-fjrx-p6mg {} braces; no patch\n",
        date_in(-1)
    )));
    let (code, out) = push_check(&r, "pre-push-audit-js", "refs/tags/v4.3.0");
    assert_ne!(code, 0, "{out}");
    assert!(out.contains("expired on"), "{out}");
    assert!(out.contains("not waived: GHSA-3gc7-fjrx-p6mg"), "{out}");

    let r = shipped_braces_repo(Some(format!(
        "GHSA-aaaa-bbbb-cccc {} something else\n",
        date_in(30)
    )));
    let (code, out) = push_check(&r, "pre-push-audit-js", "refs/tags/v4.3.0");
    assert_ne!(code, 0, "{out}");

    let r = shipped_braces_repo(None);
    let (code, _) = push_check(&r, "pre-push-audit-js", "refs/tags/v4.3.0");
    assert_ne!(code, 0);
}

/// A shipped-edges tree that cannot be read is not "dev-only": cargo
/// erroring (an ambiguous spec, a stale lock) prints no local crate either.
#[test]
fn a_rust_release_blocks_when_the_tree_cannot_answer() {
    let r = repo();
    shim(&r, "cargo-audit", "exit 0");
    shim(
        &r,
        "cargo",
        "case \"$1\" in\n\
         audit) echo 'Crate: bad'; echo 'Version: 1.0.0'; echo 'ID: RUSTSEC-2025-0001'; echo 'error: 1 vulnerability found'; exit 1;;\n\
         tree) echo 'error: failed to load manifest' >&2; exit 101;;\n\
         esac\nexit 0",
    );
    let (code, out) = push_check(&r, "pre-push-audit-rust", "refs/tags/v1.0.0");
    assert_ne!(code, 0, "an unknown is not a pass: {out}");
}

/// A waiver never vouches for a project the audit could not check.
#[test]
fn a_waiver_does_not_cover_an_unchecked_project() {
    let r = bare_repo();
    r.stage("pnpm-workspace.yaml", "packages:\n  - apps/*\n");
    r.stage("pnpm-lock.yaml", "lockfileVersion: '9.0'\n");
    r.stage("spikes/s3/pnpm-lock.yaml", "lockfileVersion: '9.0'\n");
    r.stage(
        ".greengate-audit-waivers",
        &format!("GHSA-3gc7-fjrx-p6mg {} braces; no patch\n", date_in(30)),
    );
    r.commit("chore: a workspace with a spike");
    shim(
        &r,
        "pnpm",
        "case \" $* \" in *' --ignore-workspace '*) echo 'ERR_PNPM_AUDIT_BAD_RESPONSE' >&2; exit 1;; esac\n\
         echo 'https://github.com/advisories/GHSA-3gc7-fjrx-p6mg'\n\
         echo '1 vulnerabilities found'\necho 'Severity: 1 high'\nexit 1",
    );
    let (code, out) = push_check(&r, "pre-push-audit-js", "refs/tags/v1.0.0");
    assert_ne!(code, 0, "{out}");
    assert!(out.contains("NOT checked"), "{out}");
}

/// website-builder after f180 (f189): the whole tree holds ids a release
/// does not ship, and every id the production tree holds is waived. The
/// branch run judges the production split, as the tag does, so it says the
/// tag would pass instead of "will BLOCK"; the dev-only line comes first.
#[test]
fn a_branch_push_judges_the_ids_a_release_ships() {
    let repo = bare_repo();
    repo.stage("pnpm-lock.yaml", "lockfileVersion: '9.0'\n");
    repo.stage(
        ".greengate-audit-waivers",
        &format!("GHSA-3gc7-fjrx-p6mg {} braces; no patch\n", date_in(30)),
    );
    repo.commit("chore: a pnpm workspace");
    shim(
        &repo,
        "pnpm",
        "case \" $* \" in *' --prod '*)\n\
           echo '│ More info │ https://github.com/advisories/GHSA-3gc7-fjrx-p6mg │'\n\
           echo '1 vulnerabilities found'; echo 'Severity: 1 high'; exit 1;; esac\n\
         echo '│ More info │ https://github.com/advisories/GHSA-3gc7-fjrx-p6mg │'\n\
         echo '│ More info │ https://github.com/advisories/GHSA-xxxx-yyyy-zzzz │'\n\
         echo '2 vulnerabilities found'\necho 'Severity: 2 high'\nexit 1",
    );
    let (code, out) = push_check(&repo, "pre-push-audit-js", "refs/heads/feat/x");
    assert_eq!(code, 0, "{out}");
    assert!(!out.contains("will BLOCK"), "{out}");
    let pass = out
        .find("a v* tag push will pass while it holds")
        .unwrap_or_else(|| panic!("{out}"));
    let dev = out
        .find("only in development dependencies")
        .unwrap_or_else(|| panic!("{out}"));
    assert!(dev < pass, "dev-only first, the verdict last: {out}");

    let (code, out) = push_check(&repo, "pre-push-audit-js", "refs/tags/v1.0.0");
    assert_eq!(code, 0, "the tag agrees: {out}");
    assert!(out.contains("under a reviewed waiver"), "{out}");

    // A shipped id not waived still warns that it will block.
    std::fs::write(repo.path(".greengate-audit-waivers"), "").expect("clear");
    repo.stage(".greengate-audit-waivers", "");
    repo.commit("chore: no waivers");
    let (code, out) = push_check(&repo, "pre-push-audit-js", "refs/heads/feat/x");
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("will BLOCK a v* tag push"), "{out}");
    assert!(!out.contains("this list is the whole tree"), "{out}");
}

/// A production report that names no id (npm's summary) says nothing about
/// which whole-tree ids are dev-only: none is labelled so, and the shipped
/// finding still blocks.
#[test]
fn a_production_report_without_ids_names_no_dev_only_ids() {
    let repo = bare_repo();
    repo.stage("pnpm-lock.yaml", "lockfileVersion: '9.0'\n");
    repo.commit("chore: a pnpm workspace");
    shim(
        &repo,
        "pnpm",
        "case \" $* \" in *' --prod '*)\n\
           echo '1 vulnerabilities found'; echo 'Severity: 1 high'; exit 1;; esac\n\
         echo '│ More info │ https://github.com/advisories/GHSA-aaaa-bbbb-cccc │'\n\
         echo '│ More info │ https://github.com/advisories/GHSA-xxxx-yyyy-zzzz │'\n\
         echo '2 vulnerabilities found'\necho 'Severity: 2 high'\nexit 1",
    );
    let (code, out) = push_check(&repo, "pre-push-audit-js", "refs/heads/feat/x");
    assert_eq!(code, 0, "{out}");
    assert!(!out.contains("only in development dependencies"), "{out}");
    assert!(!out.contains("GHSA-aaaa-bbbb-cccc"), "{out}");
    assert!(out.contains("will BLOCK a v* tag push"), "{out}");
}

/// A branch push names the waiver instead of promising a refusal.
#[test]
fn a_branch_push_names_the_waiver() {
    let r = shipped_braces_repo(Some(format!(
        "GHSA-3gc7-fjrx-p6mg {} braces; no patch\n",
        date_in(30)
    )));
    let (code, out) = push_check(&r, "pre-push-audit-js", "refs/heads/feat/x");
    assert_eq!(code, 0, "{out}");
    assert!(
        out.contains("a v* tag push will pass while it holds"),
        "{out}"
    );
    assert!(!out.contains("will BLOCK"), "{out}");
}

const PYPI_BLOCK: &str = "[[package]]\nname = \"NAME\"\nversion = \"1.0.0\"\nsource = { registry = \"https://pypi.org/simple\" }\n\n";
const PRIVATE_BLOCK: &str = "[[package]]\nname = \"platform-kernel\"\nversion = \"0.1.0\"\nsource = { registry = \"https://git.example.test/simple\" }\n\n";

/// A uv project with no `.venv`: committed `pyproject.toml` and `uv.lock`
/// (one shipped PyPI package, one dev-only PyPI package, one private one).
fn uv_lock_repo(lock_dir: &str) -> Repo {
    let r = bare_repo();
    let prefix = if lock_dir.is_empty() {
        String::new()
    } else {
        format!("{lock_dir}/")
    };
    r.stage(
        &format!("{prefix}pyproject.toml"),
        "[project]\nname = \"x\"\n",
    );
    let lock = [
        PYPI_BLOCK.replace("NAME", "certifi"),
        PYPI_BLOCK.replace("NAME", "dev-tool"),
        PRIVATE_BLOCK.to_string(),
    ]
    .concat();
    r.stage(&format!("{prefix}uv.lock"), &lock);
    r.commit("chore: uv project");
    // The export (with `-o`) lists everything; without `-o` it is the
    // production list the release split asks for.
    // Each call's arguments are appended to `.git/uv-calls`.
    shim(
        &r,
        "uv",
        r#"echo "$*" >> "$(git rev-parse --git-dir)/uv-calls"
out=; prev=
for a in "$@"; do [ "$prev" = -o ] && out=$a; prev=$a; done
if [ -n "$out" ]; then
  printf 'certifi==1.0.0 ; python_full_version >= "3.8"\ndev-tool==1.0.0\nplatform-kernel==0.1.0\n' > "$out"
else
  printf 'certifi==1.0.0\n'
fi"#,
    );
    r
}

/// A `pip-audit` that answers only to `--no-deps`, `--disable-pip` and
/// `-r <file>` in any order, records the file and the directory it ran in,
/// and reports `rows` as vulnerable.
fn lock_pip_audit(r: &Repo, rows: &str) {
    let record = r.path(".git/recorded");
    let _ = std::fs::remove_file(&record); // best effort: no record yet is the usual case
    shim(
        r,
        "pip-audit",
        &format!(
            r#"nd=0; di=0; rf=; prev=
for a in "$@"; do
  case "$a" in --no-deps) nd=1;; --disable-pip) di=1;; esac
  [ "$prev" = -r ] && rf=$a
  prev=$a
done
if [ $nd = 1 ] && [ $di = 1 ] && [ -n "$rf" ]; then :; else echo "wrong invocation: $*"; exit 2; fi
cat "$rf" >> {record}
pwd >> {record}
if [ -n '{rows}' ]; then
  echo 'Found 1 known vulnerability in 1 package'
  echo 'Name Version ID Fix Versions'
  echo '{rows}'
  exit 1
fi
echo 'No known vulnerabilities found'"#,
            record = record.display(),
            rows = rows
        ),
    );
}

fn recorded(r: &Repo) -> String {
    std::fs::read_to_string(r.path(".git/recorded")).unwrap_or_default()
}

fn scratch_tmp(r: &Repo) -> std::path::PathBuf {
    let scratch_dir = r.path(".git/scratch-scratch_dir");
    std::fs::create_dir_all(&scratch_dir).expect("mkdir");
    scratch_dir
}

fn leftovers(scratch_dir: &std::path::Path) -> Vec<String> {
    std::fs::read_dir(scratch_dir)
        .expect("read")
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect()
}

#[test]
fn a_uv_lock_without_a_venv_is_audited_and_a_vulnerable_one_refuses_a_tag() {
    let r = uv_lock_repo("");
    lock_pip_audit(&r, "certifi 1.0.0 PYSEC-2024-1 1.0.1");
    let scratch_dir = scratch_tmp(&r);
    let (code, out) = push_check_in(
        &r,
        "pre-push-audit-python",
        "refs/tags/v1.0.0",
        Some(&scratch_dir),
    );
    assert_ne!(code, 0, "a shipped finding must refuse the tag: {out}");
    assert!(out.contains("certifi"), "{out}");
    assert!(
        out.contains("audit-python: audited uv.lock (2 package versions, 1 skipped)"),
        "{out}"
    );
    assert!(
        out.contains("1 private/non-PyPI package skipped (platform-kernel)"),
        "{out}"
    );
    assert!(!out.contains("did NOT run"), "{out}");
    assert!(
        !out.contains(scratch_dir.to_str().unwrap()),
        "temp path leaked: {out}"
    );
    let sent = recorded(&r);
    assert!(sent.contains("certifi==1.0.0"), "{sent}");
    assert!(
        !sent.contains("platform-kernel"),
        "a private name was sent: {sent}"
    );
    assert!(!sent.contains(';'), "markers must be stripped: {sent}");
    assert_eq!(
        leftovers(&scratch_dir),
        Vec::<String>::new(),
        "temp dir must be removed"
    );

    lock_pip_audit(&r, "");
    let (code, out) = push_check_in(
        &r,
        "pre-push-audit-python",
        "refs/tags/v1.0.0",
        Some(&scratch_dir),
    );
    assert_eq!(code, 0, "{out}");
    assert_eq!(
        leftovers(&scratch_dir),
        Vec::<String>::new(),
        "temp dir must be removed"
    );
}

/// How many `uv export --no-dev` calls the shim saw.
fn production_exports(repo: &Repo) -> usize {
    std::fs::read_to_string(repo.path(".git/uv-calls"))
        .unwrap_or_default()
        .lines()
        .filter(|call| call.contains("--no-dev"))
        .count()
}

#[test]
fn a_release_asks_what_ships_only_when_a_batch_has_findings() {
    let repo = uv_lock_repo("");
    lock_pip_audit(&repo, "");
    let (code, out) = push_check(&repo, "pre-push-audit-python", "refs/tags/v1.0.0");
    assert_eq!(code, 0, "{out}");
    assert_eq!(
        production_exports(&repo),
        0,
        "a clean lock needs no split: {out}"
    );

    lock_pip_audit(&repo, "dev-tool 1.0.0 PYSEC-2024-2 1.0.1");
    let (code, out) = push_check(&repo, "pre-push-audit-python", "refs/tags/v1.0.0");
    assert_eq!(code, 0, "{out}");
    assert_eq!(production_exports(&repo), 1, "{out}");
}

#[test]
fn a_dev_only_finding_in_the_lock_passes_a_tag() {
    let r = uv_lock_repo("");
    lock_pip_audit(&r, "dev-tool 1.0.0 PYSEC-2024-2 1.0.1");
    let (code, out) = push_check(&r, "pre-push-audit-python", "refs/tags/v1.0.0");
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("dev-only"), "{out}");
}

#[test]
fn an_all_private_lock_did_not_run_and_never_blocks() {
    let r = bare_repo();
    r.stage("pyproject.toml", "[project]\nname = \"x\"\n");
    r.stage("uv.lock", PRIVATE_BLOCK);
    r.commit("chore: private-only uv project");
    shim(&r, "uv", "o=; p=; for a in \"$@\"; do [ \"$p\" = -o ] && o=$a; p=$a; done\n[ -n \"$o\" ] && echo 'platform-kernel==0.1.0' > \"$o\"");
    lock_pip_audit(&r, "certifi 1.0.0 PYSEC-2024-1 1.0.1");
    let (code, out) = push_check(&r, "pre-push-audit-python", "refs/tags/v1.0.0");
    assert_eq!(code, 0, "unavailable never blocks: {out}");
    assert!(out.contains("did NOT run"), "{out}");
    assert!(out.contains("1 private/non-PyPI package skipped"), "{out}");
    assert_eq!(recorded(&r), "", "pip-audit must not have been called");
}

#[test]
fn a_failed_export_warns_and_does_not_block() {
    let r = uv_lock_repo("");
    shim(
        &r,
        "uv",
        "echo 'error: lockfile needs to be updated' >&2\nexit 2",
    );
    lock_pip_audit(&r, "certifi 1.0.0 PYSEC-2024-1 1.0.1");
    let scratch_dir = scratch_tmp(&r);
    let (code, out) = push_check_in(
        &r,
        "pre-push-audit-python",
        "refs/tags/v1.0.0",
        Some(&scratch_dir),
    );
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("did NOT run"), "{out}");
    assert!(out.contains("lockfile needs to be updated"), "{out}");
    assert!(
        out.contains("Next: `uv export --frozen` at the repo root"),
        "{out}"
    );
    assert_eq!(recorded(&r), "");
    assert_eq!(
        leftovers(&scratch_dir),
        Vec::<String>::new(),
        "temp dir must be removed"
    );
}

#[test]
fn a_nested_uv_lock_is_audited_from_its_own_directory() {
    let r = uv_lock_repo("a");
    lock_pip_audit(&r, "certifi 1.0.0 PYSEC-2024-1 1.0.1");
    let (code, out) = push_check(&r, "pre-push-audit-python", "refs/tags/v1.0.0");
    assert_ne!(code, 0, "{out}");
    assert!(out.contains("audited a/uv.lock"), "{out}");
    assert!(recorded(&r).trim_end().ends_with("/a"), "{}", recorded(&r));
}

/// The first batch's `pip-audit` answer: one vulnerable row.
const FIRST_BATCH_VULNERABLE: &str = "echo 'Found 1 known vulnerability in 1 package'; echo 'Name Version ID Fix Versions'; echo 'certifi 1.0.0 PYSEC-2024-1 1.0.1'; exit 1";
/// The first batch's `pip-audit` answer: clean.
const FIRST_BATCH_CLEAN: &str = "echo 'No known vulnerabilities found'; exit 0";

/// A lock exporting two versions of one PyPI name, so two batches. The
/// `pip-audit` shim answers the file naming 1.0.0 with `first_batch_answer`
/// and exits 2 with no output for the other.
fn two_batch_repo(first_batch_answer: &str) -> Repo {
    let r = bare_repo();
    r.stage("pyproject.toml", "[project]\nname = \"x\"\n");
    let lock = [
        PYPI_BLOCK.replace("NAME", "certifi"),
        PYPI_BLOCK.replace("NAME", "certifi"),
    ]
    .concat();
    r.stage("uv.lock", &lock);
    r.commit("chore: uv project");
    shim(
        &r,
        "uv",
        r#"out=; prev=
for a in "$@"; do [ "$prev" = -o ] && out=$a; prev=$a; done
if [ -n "$out" ]; then
  printf 'certifi==1.0.0\ncertifi==2.0.0\n' > "$out"
else
  printf 'certifi==1.0.0\ncertifi==2.0.0\n'
fi"#,
    );
    shim(
        &r,
        "pip-audit",
        &format!(
            r#"rf=; prev=
for a in "$@"; do [ "$prev" = -r ] && rf=$a; prev=$a; done
if grep -q '1.0.0' "$rf"; then
  {first_batch_answer}
fi
exit 2"#
        ),
    );
    r
}

#[test]
fn a_batch_that_could_not_answer_never_reads_as_a_clean_pass() {
    let r = two_batch_repo(FIRST_BATCH_VULNERABLE);
    let (code, out) = push_check(&r, "pre-push-audit-python", "refs/tags/v1.0.0");
    assert_ne!(code, 0, "the vulnerable batch refuses the tag: {out}");
    assert!(out.contains("certifi"), "{out}");
    assert!(out.contains("could not answer"), "{out}");
    assert!(out.contains("(no output)"), "{out}");
    assert!(
        out.contains("Next: `pip-audit --version` to check the install"),
        "a silent failure is not blamed on the network: {out}"
    );

    let r = two_batch_repo(FIRST_BATCH_CLEAN);
    let (code, out) = push_check(&r, "pre-push-audit-python", "refs/tags/v1.0.0");
    assert_eq!(code, 0, "unavailable never blocks: {out}");
    assert!(out.contains("NOT fully checked"), "{out}");
    assert!(out.contains("(no output)"), "{out}");
}

/// A fake pip-audit that records every argv and every `-r` input it is
/// given, and answers clean (decisions f142).
fn recording_pip_audit(r: &Repo) {
    let record = r.path(".git/recorded");
    let _ = std::fs::remove_file(&record); // best effort: no record yet is the usual case
    shim(
        r,
        "pip-audit",
        &format!(
            r#"echo "ARGV $*" >> {record}
prev=
for a in "$@"; do
  [ "$prev" = -r ] && cat "$a" >> {record}
  prev=$a
done
echo 'No known vulnerabilities found'
exit 0"#,
            record = record.display()
        ),
    );
}

/// What f142 holds back, end to end: a name uv annotated with another
/// index, and an unannotated one while a private index is configured,
/// reach no argv and no input pip-audit reads; the index's credential is
/// in no output; the branch push still exits 0.
#[test]
fn a_name_that_cannot_be_shown_public_is_never_sent() {
    let r = repo();
    std::fs::write(
        r.path("requirements.txt"),
        "six==1.16.0 \\\n    --hash=sha256:aaaa\n    # from https://pypi.org/simple\n\
         torch==2.14.0+cpu \\\n    --hash=sha256:bbbb\n    # from https://download.pytorch.org/whl/cpu\n\
         internal-lib==1.0 \\\n    --hash=sha256:cccc\n",
    )
    .expect("write");
    recording_pip_audit(&r);
    let private = [("PIP_EXTRA_INDEX_URL", "https://u:tok@pkgs.example/simple")];
    let (code, out) = push_check_with(
        &r,
        "pre-push-audit-python",
        "refs/heads/feat/x",
        None,
        &private,
    );
    assert_eq!(code, 0, "a gap never blocks a branch push: {out}");
    let sent = recorded(&r);
    assert!(sent.contains("six==1.16.0"), "{sent}");
    assert!(!sent.contains("torch"), "{sent}");
    assert!(!sent.contains("internal-lib"), "{sent}");
    assert!(!sent.contains("pkgs.example"), "{sent}");
    assert!(
        out.contains("1 private/non-PyPI package skipped (torch)"),
        "{out}"
    );
    assert!(
        out.contains(
            "1 package not sent (internal-lib): no index shown for them, and \
             pkgs.example (PIP_EXTRA_INDEX_URL) is not PyPI — NOT fully checked"
        ),
        "{out}"
    );
    assert!(
        out.contains(
            "Next: `uv pip compile --generate-hashes --emit-index-annotation` \
             (so each pin names its index)"
        ),
        "{out}"
    );
    assert!(out.contains("NOT checked"), "{out}");
    assert!(!out.contains("tok"), "{out}");

    // Without the private index only torch, annotated elsewhere, is held.
    recording_pip_audit(&r);
    let (code, out) = push_check(&r, "pre-push-audit-python", "refs/heads/feat/x");
    assert_eq!(code, 0, "{out}");
    let sent = recorded(&r);
    assert!(sent.contains("internal-lib==1.0"), "{sent}");
    assert!(!sent.contains("torch"), "{sent}");
    assert!(
        out.contains("audit-python: audited requirements.txt (2 package versions, 1 skipped)"),
        "{out}"
    );
    assert!(out.contains("no known vulnerabilities"), "{out}");

    // Every name held: nothing to send, the audit did NOT run.
    std::fs::write(
        r.path("requirements.txt"),
        "torch==2.14.0+cpu \\\n    --hash=sha256:bbbb\n    # from https://download.pytorch.org/whl/cpu\n",
    )
    .expect("write");
    recording_pip_audit(&r);
    let (_, out) = push_check(&r, "pre-push-audit-python", "refs/heads/feat/x");
    assert!(recorded(&r).is_empty(), "{out}");
    assert!(
        out.contains("no PyPI package to audit — the audit did NOT run"),
        "{out}"
    );
}

/// An unhashed file resolves, and a resolve sends every dependency's name:
/// with a non-PyPI source in sight (an index, a direct reference), nothing
/// is sent and the directory is named NOT checked.
#[test]
fn an_unhashed_file_beside_a_private_index_is_not_sent() {
    let r = repo();
    std::fs::write(r.path("requirements.txt"), "six==1.16.0\n").expect("write");
    recording_pip_audit(&r);
    let private = [("PIP_INDEX_URL", "https://u:tok@pkgs.example/simple")];
    let (code, out) = push_check_with(
        &r,
        "pre-push-audit-python",
        "refs/heads/feat/x",
        None,
        &private,
    );
    assert_eq!(code, 0, "{out}");
    assert!(recorded(&r).is_empty(), "pip-audit must not run: {out}");
    assert!(
        out.contains(
            "not sent: pkgs.example (PIP_INDEX_URL) is not PyPI, and a resolve \
             sends every dependency — did NOT run"
        ),
        "{out}"
    );
    assert!(!out.contains("tok"), "{out}");

    // A pip config file that names one (PIP_CONFIG_FILE adds to the rest).
    let conf = r.path(".git/pip.conf");
    std::fs::write(
        &conf,
        "[global]\nextra-index-url = https://conf.example/simple\n",
    )
    .expect("write");
    let home = r.path(".git/home");
    std::fs::create_dir_all(&home).expect("mkdir");
    let named = [
        ("PIP_CONFIG_FILE", conf.to_str().expect("utf-8")),
        ("HOME", home.to_str().expect("utf-8")),
        ("XDG_CONFIG_DIRS", home.to_str().expect("utf-8")),
    ];
    let (_, out) = push_check_with(
        &r,
        "pre-push-audit-python",
        "refs/heads/feat/x",
        None,
        &named,
    );
    assert!(recorded(&r).is_empty(), "{out}");
    assert!(out.contains("conf.example ("), "{out}");

    // A direct reference needs no index to be private; beside an index it
    // is one more source, and the whole file is still held.
    std::fs::write(r.path("requirements.txt"), "-e .\nsix==1.16.0\n").expect("write");
    let (_, out) = push_check_with(
        &r,
        "pre-push-audit-python",
        "refs/heads/feat/x",
        None,
        &private,
    );
    assert!(recorded(&r).is_empty(), "{out}");
    assert!(
        out.contains("a direct reference (requirements.txt line 1) +1 more source"),
        "{out}"
    );

    // A file this route cannot read (not UTF-8) shows nothing public.
    std::fs::write(r.path("requirements.txt"), b"six==1.16.0\n\xff\xfe\n").expect("write");
    let (_, out) = push_check(&r, "pre-push-audit-python", "refs/heads/feat/x");
    assert!(recorded(&r).is_empty(), "{out}");
    assert!(
        out.contains("an unread include (requirements.txt)"),
        "{out}"
    );

    // No source at all: today's resolve, argv unchanged.
    std::fs::write(r.path("requirements.txt"), "six==1.16.0\n").expect("write");
    let (_, out) = push_check(&r, "pre-push-audit-python", "refs/heads/feat/x");
    assert!(
        recorded(&r).starts_with("ARGV -r requirements.txt\n"),
        "{}\n{out}",
        recorded(&r)
    );
}

/// f50: a split follows `-r` and `-c` includes: a reference beside an include,
/// and a reference inside an included file, are held without holding the
/// whole directory.
#[test]
fn a_split_follows_includes() {
    let checkout = repo();
    std::fs::write(checkout.path("constraints.txt"), "six<2\n").expect("write");
    std::fs::write(
        checkout.path("base.txt"),
        "lib @ https://x.example/lib.whl\nidna==3.7\n",
    )
    .expect("write");
    std::fs::write(
        checkout.path("requirements.txt"),
        "-e .\n-r base.txt\n-c constraints.txt\nsix==1.16.0\n",
    )
    .expect("write");
    recording_pip_audit(&checkout);
    let (code, out) = push_check(&checkout, "pre-push-audit-python", "refs/heads/feat/x");
    assert_eq!(code, 0, "{out}");
    let sent = recorded(&checkout);
    assert!(!sent.starts_with("ARGV -r requirements.txt"), "{sent}");
    let lines: Vec<&str> = sent.lines().skip(1).collect();
    assert_eq!(lines.len(), 3, "{sent}");
    assert_eq!(lines[0], "idna==3.7", "{sent}");
    assert!(
        lines[1].starts_with("-c /") && lines[1].ends_with("constraints.txt"),
        "{sent}"
    );
    assert_eq!(lines[2], "six==1.16.0", "{sent}");
    assert!(
        out.contains(
            "2 direct references not sent (requirements.txt line 1, base.txt line 1)\n  \
             their own dependencies NOT checked"
        ),
        "{out}"
    );
    assert!(out.contains("(direct references not sent)"), "{out}");

    // A reference only inside an include.
    std::fs::write(
        checkout.path("requirements.txt"),
        "-r base.txt\nsix==1.16.0\n",
    )
    .expect("write");
    recording_pip_audit(&checkout);
    let (code, out) = push_check(&checkout, "pre-push-audit-python", "refs/heads/feat/x");
    assert_eq!(code, 0, "{out}");
    let sent = recorded(&checkout);
    assert_eq!(
        sent.lines().skip(1).collect::<Vec<_>>(),
        ["idna==3.7", "six==1.16.0"],
        "{sent}"
    );
    assert!(
        out.contains("1 direct reference not sent (base.txt line 1)"),
        "{out}"
    );
}

/// f29: a file whose only non-PyPI sources are direct references on its own
/// lines is audited on the rest; only the references are held, named by
/// line, and the directory reads NOT fully checked (their own dependencies
/// were not resolved). Their lines reach no input pip-audit reads.
#[test]
fn a_direct_reference_is_held_and_the_rest_is_audited() {
    let checkout = repo();
    let held = "audit-python: 1 direct reference not sent (requirements.txt line 1)\n  \
                its own dependencies NOT checked";
    let gap = "(direct references not sent)";

    // Unhashed: the kept lines resolve from a private copy.
    std::fs::write(checkout.path("requirements.txt"), "-e .\nsix==1.16.0\n").expect("write");
    recording_pip_audit(&checkout);
    let (code, out) = push_check(&checkout, "pre-push-audit-python", "refs/heads/feat/x");
    assert_eq!(code, 0, "a gap never blocks a branch push: {out}");
    let sent = recorded(&checkout);
    assert!(!sent.starts_with("ARGV -r requirements.txt"), "{sent}");
    // The private copy pip-audit read holds the kept line, exactly.
    assert_eq!(
        sent.lines().skip(1).collect::<Vec<_>>(),
        ["six==1.16.0"],
        "{sent}"
    );
    assert!(out.contains(held), "{out}");
    assert!(out.contains(gap), "{out}");
    assert!(
        !out.contains("greengate-audit-python"),
        "no temp path: {out}"
    );

    // A clean answer beside a reference is a gap, and a gap refuses no tag.
    let (code, out) = push_check(&checkout, "pre-push-audit-python", "refs/tags/v1.0.0");
    assert_eq!(code, 0, "{out}");
    assert!(out.contains(gap), "{out}");

    // A reference over a continuation goes as one logical line.
    std::fs::write(
        checkout.path("requirements.txt"),
        "-e \\\n  .\nsix==1.16.0\n",
    )
    .expect("write");
    recording_pip_audit(&checkout);
    let (_, out) = push_check(&checkout, "pre-push-audit-python", "refs/heads/feat/x");
    let sent = recorded(&checkout);
    assert_eq!(
        sent.lines().skip(1).collect::<Vec<_>>(),
        ["six==1.16.0"],
        "{sent}"
    );
    assert!(out.contains(held), "{out}");

    // A finding in a kept pin refuses the tag.
    shim(
        &checkout,
        "pip-audit",
        "echo 'Found 1 known vulnerability in 1 package'\nexit 1",
    );
    let (code, out) = push_check(&checkout, "pre-push-audit-python", "refs/tags/v1.0.0");
    assert_ne!(code, 0, "{out}");
    assert!(
        out.contains("Found 1 known vulnerability in 1 package"),
        "the finding refuses it, not the gap: {out}"
    );

    // Hashed: the kept pins go in a batch; the references add to the skips.
    std::fs::write(
        checkout.path("requirements.txt"),
        "-e .\nsix==1.16.0 \\\n    --hash=sha256:aaaa\npkg @ https://x.example/pkg.whl\n",
    )
    .expect("write");
    recording_pip_audit(&checkout);
    let (code, out) = push_check(&checkout, "pre-push-audit-python", "refs/heads/feat/x");
    assert_eq!(code, 0, "{out}");
    let sent = recorded(&checkout);
    // Every batch file holds the kept pin alone.
    assert_eq!(
        sent.lines()
            .filter(|line| !line.starts_with("ARGV "))
            .collect::<Vec<_>>(),
        ["six==1.16.0"],
        "{sent}"
    );
    assert!(
        out.contains(
            "2 direct references not sent (requirements.txt lines 1, 4)\n  \
             their own dependencies NOT checked"
        ),
        "{out}"
    );
    assert!(
        out.contains("audited requirements.txt (1 package version, 2 skipped)"),
        "{out}"
    );
    assert!(out.contains(gap), "{out}");

    // Beside a pin annotated with another index: both are held.
    std::fs::write(
        checkout.path("requirements.txt"),
        "-e .\nsix==1.16.0 \\\n    --hash=sha256:aaaa\n    # from https://pypi.org/simple\n\
         torch==2.14.0+cpu \\\n    --hash=sha256:bbbb\n    # from https://download.pytorch.org/whl/cpu\n",
    )
    .expect("write");
    recording_pip_audit(&checkout);
    let (_, out) = push_check(&checkout, "pre-push-audit-python", "refs/heads/feat/x");
    assert!(
        !recorded(&checkout).contains("torch"),
        "{}",
        recorded(&checkout)
    );
    assert!(
        out.contains("1 private/non-PyPI package skipped (torch)"),
        "{out}"
    );
    assert!(
        out.contains("audited requirements.txt (1 package version, 2 skipped)"),
        "{out}"
    );

    // Beside only pins of another index: nothing to send, the audit did
    // NOT run, and the private name is still named.
    std::fs::write(
        checkout.path("requirements.txt"),
        "-e .\ntorch==2.14.0+cpu \\\n    --hash=sha256:bbbb\n    # from https://download.pytorch.org/whl/cpu\n",
    )
    .expect("write");
    recording_pip_audit(&checkout);
    let (code, out) = push_check(&checkout, "pre-push-audit-python", "refs/heads/feat/x");
    assert_eq!(code, 0, "{out}");
    assert!(recorded(&checkout).is_empty(), "{}", recorded(&checkout));
    assert!(
        out.contains("1 private/non-PyPI package skipped (torch)"),
        "{out}"
    );
    assert!(
        out.contains("no PyPI package to audit — the audit did NOT run"),
        "{out}"
    );

    // Whatever could hide a reference keeps the whole hold: a second option
    // on a line, an environment variable, nothing left (an include is
    // followed since f50).
    for text in [
        "-e .\nsix==1.16.0\n--pre -e ./private\n",
        "-e .\nsix==1.16.0\n${PRIVATE_REQ}\n",
        "-e .\n",
    ] {
        std::fs::write(checkout.path("requirements.txt"), text).expect("write");
        recording_pip_audit(&checkout);
        let (code, out) = push_check(&checkout, "pre-push-audit-python", "refs/heads/feat/x");
        assert_eq!(code, 0, "{out}");
        assert!(
            recorded(&checkout).is_empty(),
            "{text:?} must send nothing: {out}"
        );
        assert!(
            out.contains("not sent: a direct reference (requirements.txt line 1)"),
            "{text:?}: {out}"
        );
    }
}

/// A fake pip-audit that records its argv and answers clean, without ever
/// opening its `-r` input: a FIFO there must not block the test a second
/// time (f30).
fn argv_only_pip_audit(r: &Repo) {
    let record = r.path(".git/recorded");
    let _ = std::fs::remove_file(&record); // best effort: no record yet is the usual case
    shim(
        r,
        "pip-audit",
        &format!(
            "echo \"ARGV $*\" >> {record}\necho 'No known vulnerabilities found'\nexit 0",
            record = record.display()
        ),
    );
}

/// How long the FIFO test waits for the check. A failure detector only:
/// the passing run returns at once, a regression blocks forever.
const FIFO_CHECK_BOUND: std::time::Duration = std::time::Duration::from_secs(60);

/// A FIFO under the tracked name `requirements.txt` is never opened: the
/// check returns, says why the audit did NOT run, and never starts
/// pip-audit (f30). Before f30 the read blocked the push hook.
#[test]
fn a_fifo_named_requirements_txt_never_blocks_the_push() {
    let r = repo();
    let fifo = r.path("requirements.txt");
    std::fs::remove_file(&fifo).expect("rm");
    let made = std::process::Command::new("mkfifo")
        .arg(&fifo)
        .status()
        .is_ok_and(|s| s.success());
    assert!(made, "mkfifo failed: the FIFO case would go unchecked");
    argv_only_pip_audit(&r);
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let (code, out) = push_check(&r, "pre-push-audit-python", "refs/heads/feat/x");
        let _ = tx.send((code, out, recorded(&r))); // the test may have stopped waiting
    });
    let Ok((code, out, sent)) = rx.recv_timeout(FIFO_CHECK_BOUND) else {
        // Release the blocked reader so the child can end, then fail.
        std::thread::spawn(move || {
            let _ = std::fs::OpenOptions::new().write(true).open(&fifo); // best effort: an Err means no reader is left to release
        });
        panic!("pre-push-audit-python blocked on a FIFO named requirements.txt");
    };
    assert_eq!(code, 0, "a gap never blocks a branch push: {out}");
    assert!(sent.is_empty(), "pip-audit ran: {sent}");
    assert!(
        out.contains(
            "audit-python: requirements.txt is a FIFO (named pipe), not a regular file — the audit did NOT run"
        ),
        "{out}"
    );
    assert!(
        out.contains("Next: remove it, then `git checkout -- requirements.txt`"),
        "{out}"
    );
    assert!(!out.contains("unread include"), "{out}");
}

/// A directory in a nested project's `requirements.txt` place is named by
/// its repository-relative path, once, and the Next line targets that
/// path, quoted for a shell (f30).
#[test]
fn a_directory_named_requirements_txt_is_named_by_its_path() {
    let r = repo();
    r.stage("my svc/requirements.txt", "six==1.16.0\n");
    r.commit("chore: a nested project");
    std::fs::remove_file(r.path("requirements.txt")).expect("rm");
    std::fs::remove_file(r.path("my svc/requirements.txt")).expect("rm");
    std::fs::create_dir(r.path("my svc/requirements.txt")).expect("mkdir");
    argv_only_pip_audit(&r);
    let (code, out) = push_check(&r, "pre-push-audit-python", "refs/heads/feat/x");
    assert_eq!(code, 0, "a gap never blocks a branch push: {out}");
    assert!(
        out.contains(
            "audit-python: my svc/requirements.txt is a directory, not a regular file — the audit did NOT run"
        ),
        "{out}"
    );
    assert!(
        out.contains("Next: remove it, then `git checkout -- 'my svc/requirements.txt'`"),
        "{out}"
    );
    assert!(!out.contains("requirements.txt: requirements.txt"), "{out}");

    // A release push is not blocked either: the directory is named NOT
    // checked, as any directory the audit could not answer for.
    let (code, out) = push_check(&r, "pre-push-audit-python", "refs/tags/v1.0.0");
    assert_eq!(code, 0, "{out}");
    assert!(
        out.contains(
            "the audit could not answer in my svc (not a regular file) — NOT checked there"
        ),
        "{out}"
    );
}

/// ADR-0055 on the venv route (f02): a package the lock gives another
/// registry, or installed from a direct reference, is never named to
/// pip-audit, and the skip is counted in the usual line.
#[test]
fn the_venv_route_never_sends_a_private_name() {
    let repo = bare_repo();
    repo.stage("pyproject.toml", "[project]\nname = \"x\"\n");
    repo.stage(
        "uv.lock",
        "version = 1\n\n[[package]]\nname = \"requests\"\nversion = \"2.0.0\"\n\
         source = { registry = \"https://pypi.org/simple\" }\n\n\
         [[package]]\nname = \"platform-kernel\"\nversion = \"1.0.0\"\n\
         source = { registry = \"https://private.example/simple\" }\n",
    );
    repo.commit("chore: uv project");
    let sp = repo.path(".venv/lib/python3.13/site-packages");
    for dist in [
        "requests-2.0.0",
        "platform_kernel-1.0.0",
        "vcs_thing-0.1.0",
        "workspace_member-0.0.1",
        "torch-2.1.0+cpu",
        "Old_Dup-1.9.0",
        "mixed-1.0.0",
        "mixed-2.0.0",
        "old_dup-1.10.0",
    ] {
        std::fs::create_dir_all(sp.join(format!("{dist}.dist-info"))).unwrap();
    }
    std::fs::write(
        sp.join("vcs_thing-0.1.0.dist-info/direct_url.json"),
        "{\"url\": \"git+https://example/x\", \"vcs_info\": {}}",
    )
    .unwrap();
    std::fs::write(
        sp.join("mixed-1.0.0.dist-info/direct_url.json"),
        "{\"url\": \"git+https://example/m\"}",
    )
    .unwrap();
    std::fs::write(
        sp.join("workspace_member-0.0.1.dist-info/direct_url.json"),
        "{\"url\": \"file:///w\", \"dir_info\": {\"editable\": true}}",
    )
    .unwrap();
    let record = repo.path("sent.txt");
    shim(
        &repo,
        "pip-audit",
        &format!(
            "echo \"$*\" >> {0}\nfor a in \"$@\"; do [ -f \"$a\" ] && cat \"$a\" >> {0}; done\n\
             echo 'No known vulnerabilities found'\nexit 0",
            record.display()
        ),
    );
    let (code, out) = push_check(&repo, "pre-push-audit-python", "refs/tags/v1.0.0");
    assert_eq!(code, 0, "{out}");
    let sent = std::fs::read_to_string(&record).unwrap();
    assert!(sent.contains("requests==2.0.0"), "{sent}");
    assert!(!sent.contains("--path"), "{sent}");
    assert!(
        sent.contains("torch==2.1.0\n"),
        "local version stripped: {sent}"
    );
    assert!(
        sent.contains("old-dup==1.10.0"),
        "highest duplicate: {sent}"
    );
    assert!(!sent.contains("old-dup==1.9.0"), "{sent}");
    for private in ["platform", "kernel", "vcs", "workspace", "mixed"] {
        assert!(!sent.contains(private), "{private} was sent: {sent}");
    }
    assert!(
        out.contains("3 private/non-PyPI packages skipped (mixed +2 more)"),
        "{out}"
    );
}

/// A venv whose every package is private or editable sends nothing: said,
/// never a clean pass, and pip-audit is not run.
#[test]
fn a_venv_of_only_private_names_runs_no_audit() {
    let repo = bare_repo();
    repo.stage("pyproject.toml", "[project]\nname = \"x\"\n");
    repo.commit("chore: uv project");
    let dist = repo.path(".venv/lib/python3.13/site-packages/secret_pkg-1.0.0.dist-info");
    std::fs::create_dir_all(&dist).unwrap();
    std::fs::write(
        dist.join("direct_url.json"),
        "{\n  \"url\": \"file:///p\",\n  \"dir_info\": {}\n}",
    )
    .unwrap();
    shim(&repo, "pip-audit", "echo 'pip-audit must not run'\nexit 1");
    let (code, out) = push_check(&repo, "pre-push-audit-python", "refs/tags/v1.0.0");
    assert_eq!(code, 0, "unavailable never blocks: {out}");
    assert!(
        out.contains("1 private/non-PyPI package skipped (secret-pkg)"),
        "{out}"
    );
    assert!(out.contains("did NOT run"), "{out}");
    assert!(!out.contains("must not run"), "{out}");
    assert!(out.contains("Next: nothing to fix here"), "{out}");
}

/// A tag is judged on the tagged commit's own waiver file, not on the
/// checkout the push starts from (decisions f41): a worktree whose files
/// lack the waiver does not refuse a tag that commits it, and one that has
/// it does not excuse a tag that does not.
#[test]
fn a_tag_is_judged_on_the_tagged_commits_waiver_file() {
    let repo = bare_repo();
    repo.stage("pnpm-lock.yaml", "lockfileVersion: '9.0'\n");
    repo.commit("chore: a pnpm project");
    shim(
        &repo,
        "pnpm",
        "echo '│ More info │ https://github.com/advisories/GHSA-3gc7-fjrx-p6mg │'\n\
         echo '1 vulnerabilities found'; echo 'Severity: 1 high'; exit 1",
    );
    let bare_sha = String::from_utf8(repo.git(&["rev-parse", "HEAD"]).stdout).expect("utf8");
    let bare_sha = bare_sha.trim();
    repo.stage(
        ".greengate-audit-waivers",
        &format!("GHSA-3gc7-fjrx-p6mg {} braces; no patch\n", date_in(30)),
    );
    repo.commit("chore: waive braces");
    let waived_sha = String::from_utf8(repo.git(&["rev-parse", "HEAD"]).stdout).expect("utf8");
    let waived_sha = waived_sha.trim();

    // The tag's commit commits the waiver; the push starts from a checkout
    // at it (a checkout elsewhere is refused, see the next test).
    repo.git(&["checkout", "--quiet", "--detach", waived_sha]);
    let (code, out) = push_check_at(
        &repo,
        "pre-push-audit-js",
        "refs/tags/v1.0.0",
        None,
        &[],
        waived_sha,
    );
    assert_eq!(code, 0, "the tagged commit's waiver holds: {out}");
    assert!(out.contains("under a reviewed waiver"), "{out}");

    // An annotated tag is peeled to its commit.
    repo.git(&["tag", "-a", "-m", "release", "v1.0.0", waived_sha]);
    let tag_oid = String::from_utf8(repo.git(&["rev-parse", "v1.0.0"]).stdout).expect("utf8");
    assert_ne!(
        tag_oid.trim(),
        waived_sha,
        "an annotated tag is its own object"
    );
    let (code, out) = push_check_at(
        &repo,
        "pre-push-audit-js",
        "refs/tags/v1.0.0",
        None,
        &[],
        tag_oid.trim(),
    );
    assert_eq!(code, 0, "the peeled commit's waiver holds: {out}");

    // Two tags at different commits are refused from any one checkout; two tags
    // at one commit share that commit's waiver file, so both are waived.
    let refs = [
        ("refs/tags/v1.0.0", waived_sha),
        ("refs/tags/v1.0.1", bare_sha),
    ];
    let (code, out) = push_check_refs(&repo, "pre-push-audit-js", None, &[], &refs);
    assert_ne!(code, 0, "tags at two commits are refused: {out}");
    assert!(out.contains("not at the tagged commit"), "{out}");
    let refs = [
        ("refs/tags/v1.0.0", waived_sha),
        ("refs/tags/v1.0.1", waived_sha),
    ];
    let (code, out) = push_check_refs(&repo, "pre-push-audit-js", None, &[], &refs);
    assert_eq!(code, 0, "both tags waived: {out}");

    // The tagged commit lacks the waiver, and the checkout is at it.
    repo.git(&["checkout", "--quiet", "--detach", bare_sha]);
    let (code, out) = push_check_at(
        &repo,
        "pre-push-audit-js",
        "refs/tags/v1.0.0",
        None,
        &[],
        bare_sha,
    );
    assert_ne!(
        code, 0,
        "the working tree's waiver does not excuse it: {out}"
    );
    assert!(
        out.contains("tag commit"),
        "the refusal names its source: {out}"
    );
    assert!(out.contains("commit the file and re-tag"), "{out}");
}

/// The tag audit run from a subdirectory of the checkout finds the same
/// waiver file and lockfile as from the root (decisions f286): `git show
/// <commit>:<file>` and the lockfile read are both root-relative.
#[test]
fn a_tag_audit_run_from_a_subdirectory_judges_the_same_as_from_the_root() {
    let repo = bare_repo();
    repo.stage("pnpm-lock.yaml", "lockfileVersion: '9.0'\n");
    repo.commit("chore: a pnpm project");
    shim(
        &repo,
        "pnpm",
        "echo '│ More info │ https://github.com/advisories/GHSA-3gc7-fjrx-p6mg │'\n\
         echo '1 vulnerabilities found'; echo 'Severity: 1 high'; exit 1",
    );
    let bare_sha = String::from_utf8(repo.git(&["rev-parse", "HEAD"]).stdout).expect("utf8");
    let bare_sha = bare_sha.trim();
    repo.stage(
        ".greengate-audit-waivers",
        &format!("GHSA-3gc7-fjrx-p6mg {} braces; no patch\n", date_in(30)),
    );
    repo.commit("chore: waive braces");
    let waived_sha = String::from_utf8(repo.git(&["rev-parse", "HEAD"]).stdout).expect("utf8");
    let waived_sha = waived_sha.trim();
    let sub = repo.path("pkg/deep");
    std::fs::create_dir_all(&sub).unwrap();

    repo.git(&["checkout", "--quiet", "--detach", waived_sha]);
    let (code, out) = push_check_refs_from(
        &repo,
        &sub,
        "pre-push-audit-js",
        None,
        &[],
        &[("refs/tags/v1.0.0", waived_sha)],
    );
    assert_eq!(code, 0, "the waiver is found from a subdirectory: {out}");
    assert!(out.contains("under a reviewed waiver"), "{out}");

    repo.git(&["checkout", "--quiet", "--detach", bare_sha]);
    let (code, out) = push_check_refs_from(
        &repo,
        &sub,
        "pre-push-audit-js",
        None,
        &[],
        &[("refs/tags/v1.0.0", bare_sha)],
    );
    assert_ne!(code, 0, "a tag that lacks the waiver is refused: {out}");
    assert!(out.contains("tag commit"), "{out}");
    assert!(out.contains("commit the file and re-tag"), "{out}");
}

/// A push of a tag on `HEAD`, a tag whose object is not here and a `v*` delete
/// is refused without ever printing the null placeholder, and a waiver at
/// `HEAD` does not cover the absent tag.
#[test]
fn a_mixed_push_refusal_names_no_null_oid() {
    let repo = bare_repo();
    repo.stage("Cargo.lock", "# fixture\n");
    repo.commit("chore: a rust project");
    shim(&repo, "cargo-audit", "exit 0"); // exists, so the check proceeds
    shim(&repo, "cargo", &cargo_reaching("app v0.1.0 (/repo/app)"));
    let head_oid = |repo: &Repo| {
        String::from_utf8(repo.git(&["rev-parse", "HEAD"]).stdout)
            .expect("utf8")
            .trim()
            .to_string()
    };
    let absent = "a".repeat(40);
    let null = "0".repeat(40);
    let push =
        |refs: &[(&str, &str)]| push_check_refs(&repo, "pre-push-audit-rust", None, &[], refs);

    let head = head_oid(&repo);
    let (code, out) = push(&[
        ("refs/tags/v1.0.0", &head),
        ("refs/tags/v1.0.1", &absent),
        ("refs/tags/v0.9.0", &null),
    ]);
    assert_eq!(code, 1, "{out}");
    assert!(!out.contains("0000000000"), "{out}");
    let source = out
        .lines()
        .find(|line| line.contains("waivers read from"))
        .unwrap_or_else(|| panic!("no waiver source line: {out}"));
    assert!(
        source.contains(&format!("tag commit {}", &head[..10])),
        "{out}"
    );
    assert!(
        out.contains(
            "a tag in this push names no commit in this repository, so no waiver covers \
             the push; push the other tags without it"
        ),
        "{out}"
    );
    assert!(!out.contains("commit the file and re-tag"), "{out}");

    // The waived control: the absent tag alone turns the pass into a refusal.
    repo.stage(
        ".greengate-audit-waivers",
        &format!("RUSTSEC-2025-0001 {} bad; no patch\n", date_in(30)),
    );
    repo.commit("chore: waive bad");
    let head = head_oid(&repo);
    let (code, out) = push(&[("refs/tags/v1.0.0", &head), ("refs/tags/v0.9.0", &null)]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("under a reviewed waiver"), "{out}");
    let (code, out) = push(&[
        ("refs/tags/v1.0.0", &head),
        ("refs/tags/v1.0.1", &absent),
        ("refs/tags/v0.9.0", &null),
    ]);
    assert_eq!(code, 1, "{out}");
}

/// A release is judged on the tagged commit alone: the tools read the
/// checkout's lockfile, so a checkout at another commit is refused, and one
/// at the tagged commit gets the tag's own result.
#[test]
fn a_tag_is_refused_from_a_checkout_at_another_commit() {
    let repo = bare_repo();
    repo.stage("pnpm-lock.yaml", "lockfileVersion: '9.0'\n");
    repo.commit("chore: a pnpm project");
    shim(
        &repo,
        "pnpm",
        "echo 'No known vulnerabilities found'; exit 0",
    );
    let tagged = String::from_utf8(repo.git(&["rev-parse", "HEAD"]).stdout).expect("utf8");
    let tagged = tagged.trim();
    repo.stage("README.md", "later\n");
    repo.commit("docs: later");

    let (code, out) = push_check_at(
        &repo,
        "pre-push-audit-js",
        "refs/tags/v1.0.0",
        None,
        &[],
        tagged,
    );
    assert_ne!(code, 0, "a checkout at another commit is refused: {out}");
    assert!(out.contains("not at the tagged commit"), "{out}");

    repo.git(&["checkout", "--quiet", "--detach", tagged]);
    let (code, out) = push_check_at(
        &repo,
        "pre-push-audit-js",
        "refs/tags/v1.0.0",
        None,
        &[],
        tagged,
    );
    assert_eq!(code, 0, "a checkout at the tag is judged normally: {out}");
}

/// The whole `pre-push` dispatcher (one process, one ledger) on a tag push
/// from a checkout at another commit, with two audit tools. Returns the
/// exit code and output.
fn dispatcher_tag_push(r: &Repo, tagged: &str) -> (i32, String) {
    r.git(&["config", "greengate.pushGates", "inline"]);
    let line = format!(
        "refs/tags/v1.0.0 {tagged} refs/tags/v1.0.0 {}\n",
        "0".repeat(40)
    );
    let path = format!(
        "{}:{}",
        r.path(".git/toolshims").display(),
        std::env::var("PATH").unwrap_or_default()
    );
    let mut child = crate::common::amont_cmd()
        .arg("--hooks-dir")
        .arg(r.path(".git/hooks"))
        .arg("pre-push")
        .arg("origin")
        .arg("/nonexistent")
        .current_dir(&r.dir)
        .env("PATH", path)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn");
    child
        .stdin
        .take()
        .expect("stdin")
        .write_all(line.as_bytes())
        .expect("write");
    let out = child.wait_with_output().expect("wait");
    (
        out.status.code().unwrap_or(-1),
        format!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        ),
    )
}

/// f454: with two audit tools, the first downgraded to `warn` so that it does
/// not stop the push before the second runs (the second blocks), a tag push from a checkout at another
/// commit prints the full refusal once, and the other audit says in one line
/// that it is refused for the same reason. Both still fail.
#[test]
fn a_foreign_checkout_refusal_is_printed_once_per_push() {
    let r = bare_repo();
    r.stage("pnpm-lock.yaml", "lockfileVersion: '9.0'\n");
    r.stage("Cargo.lock", "# fixture\n");
    r.commit("chore: two audit tools");
    shim(&r, "pnpm", "echo 'No known vulnerabilities found'; exit 0");
    shim(&r, "cargo-audit", "exit 0");
    shim(&r, "cargo", "exit 0");
    let tagged = String::from_utf8(r.git(&["rev-parse", "HEAD"]).stdout).expect("utf8");
    let tagged = tagged.trim().to_string();
    r.stage("README.md", "later\n");
    r.commit("docs: later");
    r.git(&["config", "greengate.severity.pre-push-audit-js", "warn"]);
    let (code, out) = dispatcher_tag_push(&r, &tagged);
    assert_ne!(code, 0, "the foreign checkout is refused: {out}");
    assert_eq!(
        out.matches("the audit reads the checkout's lockfile")
            .count(),
        1,
        "the full refusal prints once: {out}"
    );
    assert_eq!(
        out.matches("refused, the checkout is not at the tagged commit (see audit-js)")
            .count(),
        1,
        "the other audit says why it failed in one line: {out}"
    );
}

/// f461: a tag that names no commit (here a tag on a blob) beside a real one
/// waives nothing, so the refusal names that tag and says to delete or
/// re-point it, not to commit the file and re-tag; and the placeholder it
/// stands in as is neither read from git nor printed.
#[test]
fn a_mixed_push_names_the_tag_that_names_no_commit() {
    let repo = bare_repo();
    repo.stage("pnpm-lock.yaml", "lockfileVersion: '9.0'\n");
    repo.commit("chore: a pnpm project");
    shim(
        &repo,
        "pnpm",
        "echo '│ More info │ https://github.com/advisories/GHSA-3gc7-fjrx-p6mg │'\n\
         echo '1 vulnerabilities found'; echo 'Severity: 1 high'; exit 1",
    );
    let head = String::from_utf8(repo.git(&["rev-parse", "HEAD"]).stdout).expect("utf8");
    let head = head.trim();
    let blob = String::from_utf8(repo.git(&["rev-parse", "HEAD:a.txt"]).stdout).expect("utf8");
    let blob = blob.trim();
    let refs = [("refs/tags/v1.0.0", head), ("refs/tags/v1.0.1", blob)];
    let (code, out) = push_check_refs(&repo, "pre-push-audit-js", None, &[], &refs);
    assert_ne!(code, 0, "the vulnerable release is refused: {out}");
    assert!(
        out.contains(
            "refs/tags/v1.0.1 names no commit here and waives nothing; push the other tags without it, or delete or re-point it"
        ),
        "{out}"
    );
    assert!(!out.contains("re-tag"), "{out}");
    assert!(!out.contains("could not be read"), "{out}");
    assert!(!out.contains("0000000000"), "{out}");
}
