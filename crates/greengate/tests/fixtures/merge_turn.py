#!/usr/bin/env python3
"""Green PRs merge in turn: one line per base branch, in one ref on `origin`.

`refs/merge-turn/<base>` is a commit with an empty tree whose message is a JSON
list, oldest first, of {pr, owner, since, beat, held}. Every write is one push
with a lease on the sha that was read, so two writers never both win.

Exit codes: 0 held / left / printed, 75 waiting, 10 the PR's live entry belongs
to another worktree, 1 the ref cannot be read or written, 2 usage, 128+n when
signal n ended it.
"""
import argparse
import contextlib
import json
import math
import os
import random
import re
import secrets
import shlex
import signal
import subprocess
import sys
import time
from dataclasses import asdict, dataclass, replace

EXIT_OK = 0
EXIT_FAILED = 1
EXIT_USAGE = 2
EXIT_NOT_OWNER = 10
EXIT_WAITING = 75
EXIT_SIGNALLED = 128

BEAT_LIMIT = 30 * 60
HELD_LIMIT = 2 * 60 * 60
POLL_SECONDS = 15
MAX_WAIT = 540
LOST_RACE_RETRIES = 8
GIT_TIMEOUT = 60
KILL_GRACE = 2
ENDING_SIGNALS = (signal.SIGINT, signal.SIGTERM, signal.SIGHUP)
REMOTE = "origin"
OWNER_PATTERN = r"[0-9a-f]{8}"

# What a push says when another writer got there first. A ref that moved is
# also detected by reading it again, whatever the words are.
RACE_REASONS = (
    "stale info",
    "cannot lock ref",
    "failed to lock",
    "failed to update ref",
    "reference already exists",
    "incorrect old value",
)


@dataclass(frozen=True)
class Entry:
    pr: int
    owner: str
    since: int
    beat: int
    held: "int | None"


class TurnError(Exception):
    """The ref cannot be read or written: what failed, and the next command."""

    def __init__(self, what, next_command):
        super().__init__(what)
        self.what = what
        self.next_command = next_command


class RefBusy(Exception):
    """Every retry lost the race for the ref."""


class Signalled(BaseException):
    """A signal that ends the script, once git and its children are stopped."""

    def __init__(self, number):
        super().__init__(number)
        self.number = number


# the line: calculations

def expiry(entry):
    """The last moment the entry is still live."""
    ends = entry.beat + BEAT_LIMIT
    if entry.held is not None:
        ends = min(ends, entry.held + HELD_LIMIT)
    return ends


def is_live(entry, now):
    return now <= expiry(entry)


def live_entries(entries, now):
    return tuple(entry for entry in entries if is_live(entry, now))


def find(entries, pr):
    return next((entry for entry in entries if entry.pr == pr), None)


def stamp_if_first(entries, pr, now):
    """Give the first entry its `held` time when it is `pr`'s."""
    if entries and entries[0].pr == pr and entries[0].held is None:
        return (replace(entries[0], held=now),) + entries[1:]
    return entries


def serialize(entries):
    return json.dumps([asdict(entry) for entry in entries], separators=(",", ":"))


def _is_int(value):
    return type(value) is int


def parse(message):
    """The entries of a ref's message; ValueError when it is not a line."""
    rows = json.loads(message)
    if not isinstance(rows, list):
        raise ValueError("not a list")
    entries = []
    for row in rows:
        if not isinstance(row, dict) or set(row) != {"pr", "owner", "since", "beat", "held"}:
            raise ValueError("not an entry")
        if not (_is_int(row["pr"]) and row["pr"] > 0):
            raise ValueError("bad pr")
        if not (isinstance(row["owner"], str) and re.fullmatch(OWNER_PATTERN, row["owner"])):
            raise ValueError("bad owner")
        if not (_is_int(row["since"]) and _is_int(row["beat"])):
            raise ValueError("bad time")
        if not (row["held"] is None or _is_int(row["held"])):
            raise ValueError("bad held")
        entries.append(Entry(**row))
    if len({entry.pr for entry in entries}) != len(entries):
        raise ValueError("a PR twice")
    return tuple(entries)


# git: actions

class Ref:
    """`refs/merge-turn/<base>` on the worktree's own remote."""

    def __init__(self, repo, base):
        self.repo = repo
        self.base = base
        self.name = f"refs/merge-turn/{base}"
        self.locked = None  # the refusal, when the last write met a lock
        self.env = {k: v for k, v in os.environ.items()
                    if k not in ("GIT_DIR", "GIT_WORK_TREE", "GIT_INDEX_FILE", "GIT_COMMON_DIR",
                                 "GIT_OBJECT_DIRECTORY", "GIT_NAMESPACE")}
        # A fixed identity: a public remote learns neither a name nor an address.
        self.env.update(LC_ALL="C", GIT_TERMINAL_PROMPT="0", GIT_ASKPASS="", SSH_ASKPASS_REQUIRE="never",
                        GIT_AUTHOR_NAME="merge-turn", GIT_AUTHOR_EMAIL="merge-turn@localhost",
                        GIT_COMMITTER_NAME="merge-turn", GIT_COMMITTER_EMAIL="merge-turn@localhost")
        ssh = self.env.get("GIT_SSH_COMMAND")
        if not ssh:
            ssh = self._run("config", "--get", "core.sshCommand").stdout.strip()
        if not ssh:
            ssh = shlex.quote(self.env["GIT_SSH"]) if self.env.get("GIT_SSH") else "ssh"
        self.env["GIT_SSH_COMMAND"] = f"{ssh} -o BatchMode=yes"

    def command(self, *args):
        return shlex.join(["git", "-C", self.repo, *args])

    def _run(self, *args):
        try:
            process = subprocess.Popen(
                ["git", "-C", self.repo, *args], stdin=subprocess.DEVNULL, stdout=subprocess.PIPE,
                stderr=subprocess.PIPE, env=self.env, text=True, errors="replace", start_new_session=True)
        except OSError as error:
            raise TurnError(f"git cannot be run: {error}", "git --version") from error
        with process:
            try:
                out, err = process.communicate(timeout=GIT_TIMEOUT)
            except subprocess.TimeoutExpired as error:
                _kill_group(process)
                raise TurnError(f"git {args[0]} timed out after {GIT_TIMEOUT} s",
                                self.command("ls-remote", REMOTE, self.name)) from error
            except BaseException:
                _kill_group(process)
                raise
        return subprocess.CompletedProcess(args, process.returncode, out, err)

    def _git(self, *args):
        done = self._run(*args)
        if done.returncode != 0:
            sys.stderr.write(done.stderr)
            raise TurnError(f"git {args[0]} failed (exit {done.returncode})", self.command(*args))
        return done.stdout.strip()

    def owner(self):
        """This worktree's random id, kept in its git directory.

        Not derived from the host or the path: a laptop's host name changes
        with its network, and the id is pushed to the remote.
        """
        path = os.path.join(self._git("rev-parse", "--absolute-git-dir"), "merge-turn-owner")
        try:
            if not os.path.exists(path):
                _publish(path, secrets.token_hex(4))
            with open(path, encoding="ascii") as kept:
                owner = kept.read()
        except (OSError, UnicodeError) as error:
            raise TurnError(f"cannot keep this worktree's id: {error}", f"ls -l {shlex.quote(path)}") from error
        if not re.fullmatch(OWNER_PATTERN, owner):
            raise TurnError(f"not a worktree id in {path}", f"rm {shlex.quote(path)}")
        return owner

    def check_name(self):
        return self._run("check-ref-format", self.name).returncode == 0

    def sha(self):
        """The ref's sha on the remote, or "" when there is no such ref."""
        for line in self._git("ls-remote", REMOTE, self.name).splitlines():
            sha, _, name = line.partition("\t")
            if name == self.name:
                return sha
        return ""

    def read(self):
        """(sha, entries); None when the ref moved while it was being read."""
        sha = self.sha()
        if not sha:
            return "", ()
        fetch = self._run("fetch", "--quiet", "--no-tags", "--no-write-fetch-head", REMOTE, self.name)
        commit = self._run("cat-file", "commit", sha)
        if commit.returncode != 0:
            if self.sha() != sha:
                return None
            sys.stderr.write(fetch.stderr + commit.stderr)
            raise TurnError(f"cannot fetch {self.name}", self.command("fetch", REMOTE, self.name))
        try:
            return sha, parse(commit.stdout.partition("\n\n")[2])
        except (ValueError, RecursionError) as error:
            raise TurnError(f"cannot parse {self.name}: {error}",
                            self.command("push", REMOTE, "--delete", self.name)) from error

    def write(self, expected, entries):
        """Push the line over `expected`; False when the race was lost."""
        self.locked = None
        tree = self._git("mktree")
        commit = self._git("commit-tree", tree, "-m", serialize(entries))
        done = self._run("push", "--porcelain", f"--force-with-lease={self.name}:{expected}",
                         REMOTE, f"{commit}:{self.name}")
        reasons = []
        for line in done.stdout.splitlines():
            if line.startswith("!\t"):
                reasons.append(line)
            elif not (line.startswith(("To ", "Done", "*\t", "+\t", "=\t", " \t"))):
                print(line, file=sys.stderr)  # a pre-push hook's own output
        sys.stderr.write(done.stderr)
        if done.returncode == 0:
            return True
        if self.sha() != expected or any("stale info" in reason for reason in reasons):
            return False
        if any(word in reason for reason in reasons for word in RACE_REASONS):
            self.locked = reasons[0]
            return False
        for reason in reasons:
            print(reason, file=sys.stderr)
        raise TurnError(f"push of {self.name} refused (exit {done.returncode})",
                        "the same command again once the reason above is gone")


def _publish(path, text):
    """Create `path` whole or not at all; one that another call made stays."""
    draft = f"{path}.{os.getpid()}"
    try:
        with open(draft, "w", encoding="ascii") as created:
            created.write(text)
        with contextlib.suppress(FileExistsError):
            os.link(draft, path)
    finally:
        with contextlib.suppress(FileNotFoundError):
            os.unlink(draft)


def _kill_group(process):
    """Stop git and the hooks or ssh it started: they share its own session.

    SIGTERM first, so that git removes its lock files.
    """
    for number in (signal.SIGTERM, signal.SIGKILL):
        try:
            os.killpg(process.pid, number)
        except (ProcessLookupError, PermissionError):
            return  # nothing of the group is left
        try:
            process.wait(timeout=KILL_GRACE)
        except subprocess.TimeoutExpired:
            continue


def update(ref, change, clock, sleep):
    """Read, apply `change(entries, now)`, write; retry a lost race.

    `change` returns (new entries or None for no write, outcome).
    """
    for attempt in range(LOST_RACE_RETRIES + 1):
        if attempt:
            sleep(random.uniform(0.1, 0.5) * attempt)
        line = ref.read()
        if line is None:
            continue
        sha, entries = line
        wanted, outcome = change(entries, math.floor(clock()))
        if wanted is None or ref.write(sha, wanted):
            return outcome
    if ref.locked:
        raise TurnError(f"{ref.name} stayed locked: {ref.locked}", ref.command("ls-remote", REMOTE, ref.name))
    raise RefBusy()


# commands

@dataclass(frozen=True)
class Held:
    pass


@dataclass(frozen=True)
class Waiting:
    first: int
    ahead: int


@dataclass(frozen=True)
class Foreign:
    owner: str
    until: int


@dataclass(frozen=True)
class Gone:
    pass


@dataclass(frozen=True)
class Taken:
    state: "Held | Waiting | Foreign | Gone"
    rejoined_at: "int | None" = None


def position_state(entries, pr):
    """Held or Waiting for `pr` among live entries that include it."""
    ahead = [entry.pr for entry in entries].index(pr)
    return Held() if ahead == 0 else Waiting(entries[0].pr, ahead)


def join(pr, owner):
    """The change that puts `pr` at the back of the line, or refreshes it."""
    def change(entries, now):
        mine = find(entries, pr)
        live = live_entries(entries, now)
        if mine is not None and is_live(mine, now):
            if mine.owner != owner:
                return None, Taken(Foreign(mine.owner, expiry(mine)))
            line = tuple(replace(entry, beat=now) if entry.pr == pr else entry for entry in live)
        else:
            line = live + (Entry(pr, owner, now, now, None),)
        line = stamp_if_first(line, pr, now)
        expired = mine is not None and mine.owner == owner and not is_live(mine, now)
        position = [entry.pr for entry in line].index(pr) + 1
        return line, Taken(position_state(line, pr), position if expired else None)
    return change


def claim_if_first(pr, owner):
    """A poll: writes only when `pr` has reached the front, to stamp `held`."""
    def change(entries, now):
        live = live_entries(entries, now)
        mine = find(live, pr)
        if mine is None or mine.owner != owner:
            return None, Gone()
        if live[0].pr != pr:
            return None, position_state(live, pr)
        line = stamp_if_first((replace(mine, beat=now),) + live[1:], pr, now)
        return line, Held()
    return change


def give_up(pr, owner):
    def change(entries, now):
        mine = find(entries, pr)
        if mine is None:
            return None, None
        if mine.owner != owner and is_live(mine, now):
            return None, Foreign(mine.owner, expiry(mine))
        return tuple(entry for entry in live_entries(entries, now) if entry.pr != pr), None
    return change


def utc(moment):
    return time.strftime("%H:%M UTC", time.gmtime(moment))


def foreign_line(pr, foreign):
    return f"#{pr} is held by another worktree (owner {foreign.owner}, expires {utc(foreign.until)})"


def take(ref, pr, owner, wait, clock, sleep, monotonic):
    deadline = monotonic() + wait
    taken = update(ref, join(pr, owner), clock, sleep)
    state = taken.state
    took = 0.0
    while isinstance(state, Waiting) and monotonic() + POLL_SECONDS + took <= deadline:
        sleep(POLL_SECONDS)
        started = monotonic()
        state = update(ref, claim_if_first(pr, owner), clock, sleep)
        took = monotonic() - started
    prefix = "" if taken.rejoined_at is None else f"place expired; rejoined at position {taken.rejoined_at}; "
    if isinstance(state, Foreign):
        print(foreign_line(pr, state))
        return EXIT_NOT_OWNER
    if isinstance(state, Held):
        print(f"{prefix}held: #{pr} has the turn on {ref.base}")
        return EXIT_OK
    if isinstance(state, Gone):
        print(f"{prefix}waiting: #{pr} is no longer in line on {ref.base}; take again to rejoin")
        return EXIT_WAITING
    if isinstance(state, Waiting):
        print(f"{prefix}waiting: #{state.first} holds the turn on {ref.base}, {state.ahead} ahead of #{pr}")
        return EXIT_WAITING
    raise AssertionError(f"unknown state {state!r}")


def leave(ref, pr, owner, clock, sleep):
    foreign = update(ref, give_up(pr, owner), clock, sleep)
    if foreign is not None:
        print(foreign_line(pr, foreign))
        return EXIT_NOT_OWNER
    print(f"left: #{pr} is not in line on {ref.base}")
    return EXIT_OK


def status_rows(entries, now):
    rows = []
    for position, entry in enumerate(live_entries(entries, now), 1):
        age = max(0, now - entry.beat) // 60
        state = "holding" if position == 1 else "waiting"
        rows.append(f"{position:>2}  #{entry.pr:<7} {entry.owner}  beat {age:>2}m ago  {state}")
    return rows or ["no one in line"]


def status(ref, clock, sleep):
    rows = update(ref, lambda entries, now: (None, status_rows(entries, now)), clock, sleep)
    print("\n".join(rows))
    return EXIT_OK


def _positive(text):
    number = int(text)
    if number <= 0:
        raise argparse.ArgumentTypeError("must be a positive number")
    return number


def _wait_seconds(text):
    number = int(text)
    if not 0 <= number <= MAX_WAIT:
        raise argparse.ArgumentTypeError(f"must be 0 to {MAX_WAIT}")
    return number


def build_parser():
    parser = argparse.ArgumentParser(prog="merge_turn.py", description="Green PRs merge in turn.",
                                     allow_abbrev=False)
    commands = parser.add_subparsers(dest="command", required=True)
    for name, text in (("take", "join the line, or renew the place"), ("leave", "give the place up"),
                       ("status", "show the line")):
        sub = commands.add_parser(name, help=text, description=text, allow_abbrev=False)
        sub.add_argument("--repo", required=True, help="a worktree of the repository")
        sub.add_argument("--base", required=True, help="the PR's base branch")
        if name != "status":
            sub.add_argument("--pr", required=True, type=_positive, help="the PR number")
        if name == "take":
            sub.add_argument("--wait", default=0, type=_wait_seconds, help=f"seconds to poll, at most {MAX_WAIT}")
    return parser


def main(argv=None, clock=time.time, sleep=time.sleep, monotonic=time.monotonic):
    parser = build_parser()
    try:
        args = parser.parse_args(argv)
    except SystemExit as stop:
        return stop.code
    try:
        ref = Ref(args.repo, args.base)
        if not ref.check_name():
            print(f"merge_turn.py: not a branch name: {args.base}", file=sys.stderr)
            return EXIT_USAGE
        if args.command == "status":
            return status(ref, clock, sleep)
        owner = ref.owner()
        if args.command == "leave":
            return leave(ref, args.pr, owner, clock, sleep)
        return take(ref, args.pr, owner, args.wait, clock, sleep, monotonic)
    except RefBusy:
        print(f"ref busy: refs/merge-turn/{args.base} kept moving; run the command again")
        return EXIT_WAITING
    except TurnError as error:
        print(f"merge_turn.py: {error.what}\nnext: {error.next_command}", file=sys.stderr)
        return EXIT_FAILED
    except Signalled as stop:
        return EXIT_SIGNALLED + stop.number


def _raise_signalled(number, _frame):
    for ending in ENDING_SIGNALS:
        signal.signal(ending, signal.SIG_IGN)  # a second one must not cut the cleanup short
    raise Signalled(number)


if __name__ == "__main__":
    for ending in ENDING_SIGNALS:
        if signal.getsignal(ending) != signal.SIG_IGN:  # nohup ignores SIGHUP
            signal.signal(ending, _raise_signalled)
    sys.exit(main())
