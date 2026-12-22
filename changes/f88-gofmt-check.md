- The go CI templates' format step now fails when `gofmt` is missing or cannot
  run; it passed before. If you copied a go template, replace the step's command
  with `out=$(gofmt -l .) && test -z "$out"`. A `.go` file that `gofmt` cannot
  parse, a fixture under `testdata/` included, now fails the step too.
