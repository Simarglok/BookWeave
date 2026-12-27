# Pitfalls

Mistakes that have cost time, and what to do instead. Add one after a mistake that a review, the owner or a failed check caught, or that happened twice. Not for one-off slips or facts the code already shows. Remove what is no longer true.

- **A pull request closes an issue by accident.** GitHub reads "not fixed: #12" as "fixed #12". Write "Open: #12". (From arcanum-steamwoven.)
- **A pipe hides a failure.** `cargo test | tail` returns the result of `tail`. Use `set -o pipefail` or read the test summary. (From arcanum-steamwoven.)
- **AO3 blocks after a few requests.** On 27 December 2026 it answered 429 to the first pages an agent asked for. Do not open its pages to "have a look"; plan the requests and keep the answers.
- **The Mac's global git email is private.** `.git/config` of the main checkout sets the GitHub noreply address, and worktrees inherit it. In a new clone set it before the first commit.
- **zsh on the Mac.** An unquoted variable is not split into words, a pattern without a match is an error, and `sed -i` needs an empty argument: `sed -i ''`.
