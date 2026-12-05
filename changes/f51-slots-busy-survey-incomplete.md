- **`greengate slots` says when the admission lock was busy (f51).** A survey
  taken then reads only the slot records, so a slot held with no record is
  not counted. The human output now prints `incomplete: admission lock busy;
  unrecorded holds not counted; retry shortly` under its header, and
  `--json` carries `"complete":false` (`true` otherwise). The exit code is
  unchanged.
