//! The `ship` verb's entry point: it reads the options, the origin remote and the
//! credentials, builds the one production [`CliGateway`] and hands it to the
//! flow of `ship_run.rs`, which knows the forge only as a `Gateway`.

use crate::forge::{self, ForgeKind};
use crate::names::BIN;
use crate::ship_gateway::{
    check_netrc, client_cert_from, config, git_output, netrc_path, over_curl, resolve_pr,
    with_cert_hint, CliGateway, Resolve,
};
use crate::ship_run::{
    conclude, fail, flow, install_signal_handlers, millis_per_unit, parse_options, print_stdout,
    usage_line, Options, ShipStatus, DEFAULT_WAIT_SECONDS, FIRST_INTERVAL_UNITS, FORGEJO_MERGE_KEY,
    MAX_INTERVAL_UNITS,
};
use std::ffi::OsString;
use std::time::{Duration, Instant};

pub fn command(args: &[OsString]) -> i32 {
    // The cap runs on the monotonic clock from the first line the verb runs.
    let started = Instant::now();
    install_signal_handlers();
    let mut options = match parse_options(args) {
        Ok(options) => options,
        Err(error) => {
            let json = args.iter().any(|a| a == "--json");
            return fail(
                &Options {
                    json,
                    ..Options::default()
                },
                &error.to_string(),
                &usage_line(),
                ShipStatus::Usage,
            );
        }
    };
    if options.help {
        print_stdout(&usage_line());
        return 0;
    }
    let Some(url) = git_output(&["remote", "get-url", "origin"]) else {
        return fail(
            &options,
            "cannot read the origin remote",
            "run inside a clone with an origin",
            ShipStatus::Environment,
        );
    };
    let kind_override =
        config("greengate.ship.forge").and_then(|setting| ForgeKind::from_config(&setting));
    let remote = match forge::parse_remote(&url, kind_override) {
        Ok(remote) => remote,
        Err(e) => {
            return fail(
                &options,
                &e.to_string(),
                "git config greengate.ship.forge github|forgejo",
                ShipStatus::Environment,
            )
        }
    };

    let merge_enabled = remote.kind == ForgeKind::Github
        || config(FORGEJO_MERGE_KEY)
            .is_some_and(|setting| matches!(setting.as_str(), "on" | "true" | "1" | "yes"));
    let mut netrc = String::new();
    let mut cert_argv: Vec<String> = Vec::new();
    let mut client_cert = None;
    if remote.kind == ForgeKind::Forgejo {
        netrc = match netrc_path().and_then(|path| check_netrc(&path).map(|()| path)) {
            Ok(path) => path,
            Err(why) => {
                return fail(
                    &options,
                    &why,
                    "chmod 600 ~/.netrc",
                    ShipStatus::Environment,
                )
            }
        };
        if let Some((cert_path, key)) = client_cert_from(config, |name| std::env::var(name).ok()) {
            cert_argv.extend(["--cert".to_string(), cert_path.clone()]);
            if let Some(key) = &key {
                cert_argv.extend(["--key".to_string(), key.clone()]);
            }
            client_cert = Some((cert_path, key));
        }
    }

    if options.pr.is_none() {
        match resolve_pr(&remote, &netrc, &cert_argv) {
            Ok(pr) => options.pr = Some(pr),
            Err(Resolve::NoPullRequest(why)) => {
                return fail(
                    &options,
                    &why,
                    &format!("{BIN} ship <pr>"),
                    ShipStatus::NotFound,
                );
            }
            Err(Resolve::Interrupted(signal_number)) => {
                return fail(
                    &options,
                    "stopped while looking for the pull request of the branch",
                    &format!("{BIN} ship"),
                    ShipStatus::Interrupted(signal_number),
                );
            }
            Err(Resolve::Failed(why)) => {
                let why = with_cert_hint(why, over_curl(remote.kind), !cert_argv.is_empty());
                return fail(
                    &options,
                    &why,
                    &format!("{BIN} ship <pr>"),
                    ShipStatus::Environment,
                );
            }
        }
    }
    let pr = options.pr.unwrap_or(0);
    let ms_per_unit = millis_per_unit();
    let wait = Duration::from_millis(
        options
            .wait
            .unwrap_or(DEFAULT_WAIT_SECONDS)
            .saturating_mul(ms_per_unit),
    );
    let first_interval = Duration::from_millis(FIRST_INTERVAL_UNITS * ms_per_unit);
    let max_interval = Duration::from_millis(MAX_INTERVAL_UNITS * ms_per_unit);
    let gateway = CliGateway::new(
        remote,
        pr,
        netrc,
        merge_enabled,
        client_cert,
        started,
        options.wait,
    );
    let verdict = flow(&gateway, wait, first_interval, max_interval);
    conclude(&gateway, &options, pr, &verdict)
}
