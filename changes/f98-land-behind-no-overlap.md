- `greengate land` now lands a branch behind its base when `git merge-tree` is
  clean and the base changed no path the branch changed since the fork point
  (ADR-0031). It says so on stderr, the JSON carries `trial_merge`, `base_sha`
  and `overlap`, and the land journal records a `behind-base-accepted` line
  once the push is accepted. A conflict, an overlap or an answer git did not
  give still refuses with `behind-base`, now naming the overlapping paths or
  the missing answer.
