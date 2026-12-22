- `greengate ship` no longer exits 12 `conflicting` at its first read on a
  pull request Forgejo is still re-testing: it reads it up to 3 times, about
  5 s then 7.5 s apart. A real conflict is reported about 12.5 s later, unless
  GitHub already reads it `DIRTY`.
