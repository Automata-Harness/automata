---
id: ADR-0010
title: Dependency documentation is derived, disposable, and never enters git
status: accepted
date: 2026-11-21
supersedes: []
superseded_by: []
---

# ADR-0010: Dependency documentation is derived, disposable, and never enters git

## Context

An agent writing a call into a dependency needs three facts: the API's shape at
the version actually pinned, how this repository already uses it, and whether the
two still agree. Today it has none of them. It has the lockfile, which nothing
reads, and its own memory of the library, which is a version behind.

Context7 answers the first fact as a service: an MCP server over an index of tens
of thousands of libraries, version-pinned via `/owner/lib@version`. The client is
free; the index is theirs, the queries leave the machine, and the coverage is
whatever they ingested.

This harness is local-first. It also already has a coverage compiler that answers
"does this prose still describe this code" by hashing claims. External
documentation is the same kind of object: prose about code, which may have moved.

## Decision

1. **External documentation is derived and disposable.** It lives under
   `.ai/index/`, which is gitignored, beside the code graph. It is fetched at the
   pinned version, used, and thrown away; it can be rebuilt from the lockfile at
   any time. It is never a source of truth and nothing durable depends on it.

2. **Nothing third-party enters git.** The vault holds prose about _this_
   repository. A dependency's documentation, its doc comments, its examples and
   its prose are not committed, not vendored, and not quoted into a note. This is
   the rule that makes the whole design legally boring: no redistribution, no
   licence compatibility question, no CC-BY-SA surface.

3. **The vault documents the repo; the index documents the world.** A note may
   _point_ at a dependency ("we wrap nix's signal API, see `process.rs`") and may
   never restate its surface. A note whose claim is about a third-party symbol is
   refused by the coverage compiler, because there is nothing in this repository
   to hash it against and the claim would go stale silently.

4. **The ingester is its own crate.** It has network access and per-ecosystem
   extractors; the retrieval layer does not. Same split as `aih-research` versus
   the retrieval layer, and for the same reason: a different risk class, a
   different failure mode, and a permission that can be granted to one and not the
   other.

5. **A snippet carries its version, and a mismatched version is stated.** A
   signature presented as authoritative for 1.4.2 when the indexer scraped HEAD is
   worse than no signature, because the reader has no way to tell. Every fact
   carries the version it came from, and a fact whose version does not match the
   lockfile is marked.

## Consequences

- **Licensing stops being a question.** Nothing third-party is redistributed, so
  no licence needs to be checked, recorded or complied with. This is a
  consequence of decision 2 rather than a separate policy.
- **The vault's coverage compiler gets a boundary it did not have.** It already
  refuses a claim with no subject; it now also refuses a subject outside the
  repository. That is one more refusal in a crate that already models refusal
  well.
- **The index can be wrong and it does not matter.** It is disposable. A stale
  entry is a re-fetch, not a correction, and no history records it.
- **What this harness cannot do, and will not claim:** cover every ecosystem the
  way Context7 does. Rust has rustdoc JSON per published version, which is exact
  and structured. TypeScript has typedoc when the package ships types. Python has
  nothing standard. The index covers what the repository depends on, which is the
  set that matters here and is a far smaller problem than fifty thousand
  libraries.
- **The interesting query becomes possible.** Context7 knows what the docs say;
  this knows what the code does with them. "This symbol is used here, at this
  version, and the signature changed" is a question neither Context7 nor the code
  graph can answer alone.

## Alternatives considered

- **Commit the documentation into the vault.** Rejected: it makes a disposable
  artifact durable, puts third-party text in the repository's history, and turns
  every dependency bump into a documentation diff nobody reads.
- **Call Context7 over MCP.** Rejected as the primary path, not as a principle: it
  sends every query off the machine, its coverage is not this repository's
  dependency set, and it stops answering when the network does. It remains
  available as an addon for an ecosystem the local ingester does not cover.
- **Vendor documentation per dependency into `vendor/`.** Rejected for the same
  reason as the first alternative, plus the size: a Rust dependency tree's
  rustdoc JSON is large, and committing it would make the repository's size track
  its dependency count.
- **Read documentation from the crates' own source in `~/.cargo/registry`.**
  Considered and not rejected - it is a legitimate local source with no network
  at all. It is a weaker source than rustdoc JSON (doc comments only, no resolved
  types), so it is the fallback rather than the first choice.
