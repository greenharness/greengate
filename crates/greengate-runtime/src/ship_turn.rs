//! `ship`'s place in the merge line of a base branch
//! (`refs/merge-turn/<base>`): what the line answers, the wait until the turn
//! is held, and when the place is given up.
//!
//! The line is kept by the merge-when-green skill's `merge_turn.py`; nothing
//! here reads or writes it. The answers arrive through the [`Gateway`], whose
//! production side (`ship_gateway.rs`) runs the script and maps its exit code.

use crate::ship::Settled;
use crate::ship_run::{
    call_deadline, ended, interrupted, jittered, Flow, Gateway, ShipStatus, VERB_DEADLINE,
};
use std::time::Duration;

/// One call of the script is cut off after this long. Wall clock: it bounds a
/// process, so no test time unit scales it.
pub(crate) const CALL_CUT_OFF: Duration = Duration::from_secs(50);
/// What a cut-off call gets between SIGTERM and SIGKILL: the script runs git
/// in its own session and needs up to 4 s to stop it, and a surviving push
/// would write the place back.
pub(crate) const KILL_GRACE: Duration = Duration::from_secs(5);
/// Answers in a row that may be unusable before `ship` stops asking.
const MAX_UNUSABLE: u32 = 3;

/// What asking for the turn answered.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Turn {
    /// There is no line to stand in: no script, or no ref on the remote.
    NoLine,
    /// The turn is held. Carries the script's line.
    Held(String),
    /// Others are ahead. Carries the script's line.
    Waiting(String),
    /// Another worktree has this pull request's place. Carries the script's
    /// line, which names when the place expires.
    Foreign(String),
    /// The line could not be read. Carries why.
    Unusable(String),
}

/// What giving the place up answered.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Left {
    /// Not in line any more.
    Done,
    /// The place belongs to another worktree: nothing of ours to give up.
    NotOurs(String),
    /// The place may still be there. Carries why.
    Failed(String),
}

/// Where this run stands with respect to the line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Standing {
    /// Not asked, or the answer could not be read.
    #[default]
    Unasked,
    NoLine,
    Held,
    Waiting,
    Foreign,
}

/// The line this run has to do with.
#[derive(Debug, Default)]
pub(crate) struct Line {
    /// The base whose line it is; `None` when nothing is to be merged here, so
    /// the line is neither joined nor left.
    pub(crate) base: Option<String>,
    standing: Standing,
}

/// How long the wait lasts and how often it asks.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Pace {
    /// `--wait`, counted from the start of the verb.
    pub(crate) wait: Duration,
    /// The pause after an unusable answer.
    pub(crate) retry: Duration,
    /// The pause between two asks while waiting, before jitter.
    pub(crate) poll: Duration,
}

impl Line {
    /// The base the turn is held for.
    pub(crate) fn turn_base(&self) -> Option<&str> {
        self.base
            .as_deref()
            .filter(|_| self.standing == Standing::Held)
    }

    /// Ask for the turn until it is held, or there is no line to wait in. `Err`
    /// ends the flow without a merge request.
    pub(crate) fn wait_for_turn(
        &mut self,
        gateway: &dyn Gateway,
        head: &str,
        checks: &[Settled],
        pace: Pace,
    ) -> Result<(), Box<Flow>> {
        let Some(base) = self.base.clone() else {
            return Ok(());
        };
        let mut unusable = 0;
        // The last answer that others are ahead: said again only when it changes.
        let mut said: Option<String> = None;
        let mut announced = false;
        loop {
            if let Some(stopped) = interrupted(gateway, head, checks) {
                return Err(Box::new(stopped));
            }
            let turn = gateway.take_turn(&base);
            self.standing = match &turn {
                Turn::NoLine => Standing::NoLine,
                Turn::Held(_) => Standing::Held,
                Turn::Waiting(_) => Standing::Waiting,
                Turn::Foreign(_) => Standing::Foreign,
                Turn::Unusable(_) => self.standing,
            };
            // A signal during the call.
            if let Some(stopped) = interrupted(gateway, head, checks) {
                return Err(Box::new(stopped));
            }
            let pause = match turn {
                Turn::NoLine => return Ok(()),
                Turn::Held(answer) => {
                    gateway.note(&answer);
                    return Ok(());
                }
                Turn::Foreign(why) => {
                    return Err(Box::new(ended(
                        ShipStatus::Blocked,
                        head,
                        checks,
                        why,
                        vec![format!(
                            "wait for the expiry above, then run `{}`; or run it now in the \
                             worktree already shipping this pull request (see `git worktree list`)",
                            gateway.rerun_command()
                        )],
                    )));
                }
                Turn::Waiting(answer) => {
                    unusable = 0;
                    if said.as_ref() != Some(&answer) {
                        gateway.note(&answer);
                    }
                    let elapsed = gateway.elapsed();
                    if elapsed >= pace.wait {
                        return Err(Box::new(still_waiting(gateway, head, checks, &answer)));
                    }
                    said = Some(answer);
                    if !std::mem::replace(&mut announced, true) {
                        let left = pace.wait - elapsed;
                        gateway.note(&format!(
                            "waiting for the turn, deadline {} ({}s left)",
                            gateway.clock_deadline(left),
                            left.as_secs()
                        ));
                        gateway.note(&format!(
                            "next: if this call is cut off, re-run: {}",
                            gateway.rerun_command()
                        ));
                    }
                    jittered(pace.poll, gateway.jitter()).min(pace.wait - elapsed)
                }
                Turn::Unusable(why) => {
                    unusable += 1;
                    gateway.note(&format!(
                        "the merge line cannot be read ({unusable}/{MAX_UNUSABLE}): {why}"
                    ));
                    let next_ends = gateway.elapsed() + pace.retry + call_deadline();
                    if unusable >= MAX_UNUSABLE || next_ends > VERB_DEADLINE {
                        // One failure must not pass a line known to be there.
                        if let Some(answer) = &said {
                            return Err(Box::new(still_waiting(gateway, head, checks, answer)));
                        }
                        gateway.note("going on without the merge line");
                        // What the last answer left unknown is asked again on the way out.
                        self.standing = Standing::Unasked;
                        return Ok(());
                    }
                    pace.retry
                }
            };
            gateway.pause(pause);
        }
    }

    /// Give the place up once the flow has ended as `verdict`, unless the place
    /// is to be kept: a 75, whose rerun resumes it, or a head behind its base that
    /// this worktree has checked out, since the rebase is what the turn is for.
    /// Never changes the verdict.
    pub(crate) fn leave(&self, gateway: &dyn Gateway, verdict: &Flow) {
        let Some(base) = self.base.as_deref() else {
            return;
        };
        if verdict.status == ShipStatus::Pending {
            return;
        }
        // Before the first remote call, so a second signal is never swallowed.
        let stopped = gateway.signal().is_some() && verdict.status != ShipStatus::Merged;
        if stopped {
            gateway.let_next_signal_kill();
        }
        match self.standing {
            Standing::NoLine | Standing::Foreign => return,
            Standing::Held | Standing::Waiting => {}
            Standing::Unasked => {
                if !gateway.line_exists(base) {
                    return;
                }
            }
        }
        if verdict.status == ShipStatus::Behind
            && self.standing == Standing::Held
            && gateway.head_checked_out(&verdict.sha)
        {
            gateway.note(&format!(
                "the turn on {base} is kept for 30 minutes, for the rebase"
            ));
            return;
        }
        if stopped {
            gateway.note(&format!(
                "leaving the line on {base}, up to {}s; interrupt again to stop now: \
                 the leave may still finish, else the place expires within 30 minutes",
                (CALL_CUT_OFF + KILL_GRACE).as_secs()
            ));
        }
        match gateway.leave_turn(base) {
            Left::Done => {
                // Not asked for a place, it may never have had one: nothing to say.
                if self.standing != Standing::Unasked {
                    gateway.note(&format!("left the merge line on {base}"));
                }
                if stopped {
                    gateway.note("the rerun joins at the back of the line");
                }
            }
            Left::NotOurs(answer) => gateway.note(&answer),
            Left::Failed(why) => gateway.note(&format!(
                "the line was not left ({why}); the place expires within 30 minutes"
            )),
        }
    }
}

fn still_waiting(gateway: &dyn Gateway, head: &str, checks: &[Settled], answer: &str) -> Flow {
    gateway.note("a rerun within 30 minutes keeps the place");
    // The `why:` label is enough.
    let why = answer.replacen("waiting: ", "", 1);
    ended(ShipStatus::Pending, head, checks, why, vec![])
}
