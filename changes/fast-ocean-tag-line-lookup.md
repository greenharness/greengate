- `greengate land --tag v<x>` now refuses when the lookup of the release line's
  ref errors or times out; it pushed the tag unchecked before. A ref that does
  not exist behaves as before.
