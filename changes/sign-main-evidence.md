An rnd release now ships on a signed note, not a commit status. The JS
templates' new `sign` job signs the gate `ci-main-js` for main's tree after a
green rnd main run, with a CI key (secret `ATTEST_SIGNING_KEY`, principal
`ci@main`). The `evidence` job still waits for `greensummit/main-tests`, then
waits up to 15 minutes for that note and ships only when greensummit verifies
it; its timeout is now 50 minutes (ADR-0041, ADR-0087).

Before you adopt this template in an rnd repository, set the secret and add
the `ci@main` line to `allowed_signers`
([Signing main's evidence](https://greenharness.github.io/greengate/ci.html#signing-mains-evidence)).
Without them, main goes red and every release of it refuses.
