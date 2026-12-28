---
id: ADR-0004
title: SKILL.toml is the only skill format; SKILL.md is rendered, never stored
status: accepted
date: 2026-11-20
supersedes: []
superseded_by: []
---

# ADR-0004: SKILL.toml is the only skill format; SKILL.md is rendered, never stored

## Context

The skill format in the wider ecosystem is a directory with a `SKILL.md`: YAML
frontmatter for metadata, Markdown for instructions, optional adjacent scripts.
It reads well and it validates badly. Metadata in frontmatter is untyped, tools
and permissions have no schema, and a second file next to it (a manifest, a
config, a `skill.json`) immediately creates two sources of truth that drift.

The harness also needs to expose its skills to external MCP clients, and the
ecosystem format for that is a rendered Markdown document (SEP-2640). That
creates pressure to keep a `SKILL.md` on disk.

## Decision

1. **`SKILL.toml` is the only skill format.** One file declares metadata,
   instructions, Python tools, MCP servers, declared permissions and activation
   conditions. It is parsed into typed structs and validated; an unknown key is
   an error, as with any other config layer.
2. **No `SKILL.md` is read at runtime.** Discovery, activation, the prompt
   budget and tool registration all read the TOML. There is no fallback path
   that looks for Markdown.
3. **A `SKILL.md` may be rendered in memory** when an MCP client asks for a
   skill over SEP-2640. The render is a pure function of the parsed
   `SKILL.toml`. It is never read from disk and never written to disk.
4. **Instructions live in the TOML** as a multi-line string. Prose is data
   here, not a file.

## Consequences

- Authoring prose inside TOML is less pleasant than a Markdown file. Accepted:
  one typed source beats two untyped ones, and the renderer can always produce
  the Markdown view for a human.
- The MCP adapter owns a renderer (`S5.11`) whose output must be byte-stable
  for a given input, so a client can cache it.
- Skill permissions become machine-checkable at load time instead of being
  prose an operator is expected to read.
- A skill cannot ship an arbitrary data directory as "part of itself" without
  declaring it, which keeps rule 3 of ADR-0003 (no runtime fetch) honest.

## Alternatives considered

- **`SKILL.md` with YAML frontmatter, as the ecosystem does.** Rejected: untyped
  metadata, no schema for tools or permissions, and every consumer re-parses
  prose to find the tools.
- **Both formats, `SKILL.toml` preferred.** Rejected: a dual format is a drift
  generator, and the harness would have to decide which one wins on every
  field.
- **A `SKILL.md` generated on disk next to the TOML.** Rejected: a generated
  file in git is churn, and a generated file not in git is a trap for the next
  reader. Render in memory, or do not render.
- **A Python module with a `SKILL` dict as the only artifact.** Rejected:
  importing a skill to read its metadata executes it, which is the wrong
  privilege at discovery time.
