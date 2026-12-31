---
id: ADR-0009
title: A cell emits display facts, the client renders them, and the model writes no presentation
status: accepted
date: 2026-11-21
supersedes: []
superseded_by: []
---

# ADR-0009: A cell emits display facts, the client renders them, and the model writes no presentation

## Context

A harness that only prints the model's prose is a chat window. Everything a
person actually needs to see - that a file changed, which lines, that a
permission was asked, that an index pass is 40% through - is either invisible or
has to be narrated by the model in markdown, which is slow, expensive, and
non-deterministic.

Three wrong answers were available:

1. **Let the model narrate.** "I have edited `foo.rs`, replacing three lines."
   Costs tokens, arrives late, is sometimes wrong, and cannot be verified against
   anything.
2. **Let each capability print to stdout.** The bytes land in `out/<n>/stdout.txt`
   as unstructured text. A diff becomes a wall of `+`/`-` the client cannot
   colour, and a permission request becomes a sentence nobody can answer.
3. **Let the client guess from tool results.** The client sees `cell-1 ok 3` and
   nothing else, so it would have to re-parse artifact bytes to recover structure
   that was present before they were serialised.

## Decision

**A cell emits structured display facts. The client decides how to draw them.
The model writes no presentation.**

1. **The runtime exposes a `ui` namespace** beside `ai`. A capability, a skill, a
   slash command or the model itself may call `ui.diff(...)`, `ui.tree(...)`,
   `ui.table(...)`, `ui.progress(...)`. Each emits a **display frame** carrying
   typed data, not text.

2. **A display frame is a fact, not a drawing.** It says `{kind: "diff", path,
hunks: [...]}`, never `"--- a/x\n+++ b/x\n@@ ..."`. Rendering - colours,
   box-drawing, width fitting, collapsing - belongs to the client, because only
   the client knows the terminal, the theme and the density setting.

3. **The model may emit them, and so may a tool.** A cell that computes a diff
   knows what changed; asking the model to re-state it is the "LLM used where an
   algorithm belongs" that SPEC section 4 forbids. A capability that mutates the
   filesystem emits its own change fact.

4. **A frame is bounded like everything else, and an oversized one is refused.**
   A diff of 40,000 lines is not sent as 40,000 lines of frame. The fact is
   refused with a typed error naming the cap (`MAX_DISPLAY_CHARS`), and the
   refusal tells the cell to write the full text to an artifact and send a
   `note` naming its path. No partial fact reaches the client.

5. **An unknown display kind is ignored, not refused.** The protocol's `kind` is
   an open string for the same reason `tool_call.*` is: a newer runtime must not
   disconnect an older client. A client that does not know `display.diff` draws
   nothing and says nothing.

6. **A user-inserted command is a first-class emitter.** A slash command runs
   client-side or asks the daemon to run something, and its output is display
   frames like any other. There is no second rendering path for commands.

## Consequences

- **The request does not grow.** Display frames travel on the event stream, not
  in the prompt, so "one tool, zero schema tax" survives. A capability can be
  richly displayable without costing a token in the model's context.
- **Determinism is preserved where it matters.** The _fact_ is deterministic (the
  same edit produces the same hunks); the _drawing_ is not, and does not need to
  be, because nothing replays from a drawing. A replay reproduces the frames and
  the client draws them again.
- **The client can change its mind cheaply.** A new renderer, a new theme, a
  narrow terminal, a compact mode - all of it is client-side and none of it
  touches a crate that talks to a model.
- **The cost is a protocol surface to maintain.** Every display kind is a shape
  both sides agree on, and it needs a conformance test the way `PROTOCOL.md` has
  one. That is the price of not having the model narrate, and it is lower.

## Alternatives considered

- **Structured tool results, rendered by the client.** Closer to what exists, and
  rejected because a tool result is one blob per call: a cell that changes five
  files has five changes in one result, and the client would have to re-derive
  the boundaries. Display frames are per-fact, so the client never guesses.
- **A rich-text dialect the model writes** (markdown with directives). Rejected:
  it puts presentation in the model's hands, costs tokens per turn, and cannot be
  trusted - a model that forgets the directive has silently lost the display.
- **A second tool for display.** Rejected on the same ground as any second tool:
  the request carries one schema.
- **Letting the runtime write ANSI directly into stdout.** Rejected: the client
  would be a dumb pipe, the theme could not change it, and a captured artifact
  would contain escape sequences that a model reads as noise.

## Amendment: point 4 is refusal, not summary plus reference (2026-11-21)

Point 4 was written before the channel was built, and it named the wrong remedy.
It said an oversized frame became "a summary plus an artifact reference" and that
the client "draws what it can and offers the rest by name". `P1.12` built refusal
instead, and the reasons are worth keeping:

- **A partial fact is a wrong fact.** A truncated diff draws a line that was
  never in the file, and the client cannot tell a clip from a real end. The
  `TAIL_CAP_BYTES` analogy does not carry: a clipped stdout tail is a tail, while
  a clipped hunk list looks complete.
- **A summary would be a second rendering of the same fact.** "Summary plus
  reference" puts an untyped second drawing on the wire - the model-written
  presentation this ADR exists to remove - and it makes the client's `diff` path
  accept two shapes for one kind.
- **The refusing side still holds the text.** The cell has the whole fact in hand
  when it is refused, so writing it to an artifact and sending `ui.note` with the
  path costs one call and loses nothing. The client gets a boundary and a name,
  which is what point 4 was reaching for, without a partial drawing.

The mechanism is `MAX_DISPLAY_CHARS` and `ProtocolError::DisplayTooLarge` in
`crates/aih-kernel/src/protocol.rs`, and the runtime's refusal in
`python/aih_runtime/ui.py`.
