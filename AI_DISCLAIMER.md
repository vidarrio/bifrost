# AI disclaimer

Most of Bifrost was written by AI. This page answers the questions the
Archipelago community asks of every implementation.

- **Was AI used?** Yes, extensively.
- **Tools:** Anthropic's Claude, through Claude Code.
- **What for:** writing most of the code (the Rust server, the Python helpers,
  the page scripts), the tests, the documentation, and the two small
  MultiServer patches in Bifrost's Archipelago fork. Since late October 2026
  (pull request #5), a separate Claude session also reviews each change for
  bugs and security problems before it's merged; the first month's code
  went in without that per-change review.
- **How much:** most of the code and docs were written by Claude, not by
  hand. The maintainer decides what to build and how it should behave, makes
  the design and security decisions (what's sandboxed, what needs approval,
  who can do what), and directs each change.
- **Human review:** the maintainer follows every pull request, looking
  through what changed and what the AI reviewers caught. They haven't
  reviewed the code line by line. Every finding gets an answer, fixed or
  explained, before a change is merged. The maintainer also tests changes by
  using them, including in a live season with their community, reports
  problems back to be fixed, and approves every release. Automated tests
  (unit, end-to-end and browser suites) run on every code change.

Bifrost is a server tool, not an Archipelago world, and it doesn't ship any
AI-written apworlds. It does bundle one apworld, Universal Tracker, unmodified
from its authors' release, which drives the in-logic lists on game pages. Every
uploaded apworld runs in a sandbox.

What that means for you:

- **It can still be wrong.** AI-written code can contain subtle bugs or
  security flaws that review and testing missed. Treat Bifrost like any other
  young, small open-source project.
- **You run it at your own risk.** Bifrost is provided as is, without
  warranty (see [LICENSE](LICENSE)). Before exposing an instance to the
  internet, read the [user guide](docs/USER_GUIDE.md)'s notes on isolation and
  sign-in, and keep backups.
- **Apworlds are code.** Custom Archipelago worlds run arbitrary Python.
  Bifrost sandboxes them, but no sandbox is perfect. Only allow worlds you
  trust.
- **Reports are welcome.** If you find a bug, please open an issue. For a
  security problem, open an issue without the details and ask for a private
  channel.
