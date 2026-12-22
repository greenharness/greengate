- The GitHub CI templates skip, on a push to `main` in `maintenance` mode,
  the checks the merged pull request passed on the same tree, and sign them
  (ADR-0110). The suite job now needs `actions: read`, `checks: read` and
  `pull-requests: read`. greengate's own CI does the same per leg.
