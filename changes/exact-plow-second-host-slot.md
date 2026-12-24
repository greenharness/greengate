- Host slots: with automatic sizing, a second heavy job now starts beside the
  first once 60 s have passed since the last admission, whatever the one-minute
  load, unless the host is under memory pressure. The third keeps the load test.
  `git config --global greengate.hostSecondSlot 0` turns it off
  (docs/configuration.md). In the slots crate, `Sizing` gains `AutoLoad`;
  `Probe`, `WaitedBy` and `HostSizing` are now `#[non_exhaustive]`.
