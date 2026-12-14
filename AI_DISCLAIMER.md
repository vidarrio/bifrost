# AI disclaimer

Bifrost is largely AI-written. This page answers the questions the
Archipelago community asks of every implementation.

- **Was AI used?** Yes, extensively.
- **Tools:** Anthropic's Claude, through Claude Code.
- **What for:** writing nearly all of the code (the Rust server, the Python
  helpers, the page scripts), the tests, the documentation, and the two small
  MultiServer patches in Bifrost's Archipelago fork. Separate Claude sessions
  also review each change for bugs and security problems before it's merged.
- **How much:** most of the code and docs were written by Claude, not by
  hand. The maintainer decides what to build and how it should behave, makes
  the design and security decisions (what's sandboxed, what needs approval,
  who can do what), and directs each change.
- **Human review:** the maintainer follows every pull request: they read
  through what changed and what the AI reviewers found, and check that each
  finding was fixed or answered before it's merged. They haven't reviewed the
  code line by line. They also test changes by using them, including in a
  live season with their community, report problems back to be fixed, and
  approve every release. Automated tests (unit, end-to-end and browser suites)
  run on every change.

Bifrost is a server tool, not an Archipelago world. It doesn't ship any
AI-written apworlds, and it runs every uploaded apworld in a sandbox.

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
