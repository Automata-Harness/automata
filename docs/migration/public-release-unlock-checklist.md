# Public release unlock checklist (NOT to execute while private)

A public flip requires a new explicit written owner decision. Until then all
repositories stay private and publish behavior stays disabled.

1. Owner records approval to revisit the all-private rule and the date.
2. Decide whether the umbrella stops using private submodules or every
   submodule repository becomes public in a coordinated order.
3. Review and scrub secrets, personal paths and history with `gitleaks`,
   license headers and dependency licences.
4. Replace private GitHub App/PAT auth in CI (`AUTOMATA_SUBMODULE_TOKEN`) and
   rewrite `github.com/Automata-Harness/...` module/repo URLs for the public org.
5. Configure public rulesets, required `ci-required`, security features,
   CODEOWNERS/labels, community docs and Actions budget.
6. Enable crates.io Trusted Publishing/docs.rs metadata (for publishable Base
   crates only after this step), and npm/PyPI if ever applicable.
7. Re-run the full cold-cache gate, mutation/security/docs checks and public
   announcement plan.
