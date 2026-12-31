---
id: ADR-0011
title: A provider is admitted by its adapter kind, and the conformance table measures rather than admits
status: accepted
date: 2026-11-21
supersedes: []
superseded_by: []
---

# ADR-0011: A provider is admitted by its adapter kind, and the conformance table measures rather than admits

## Context

The requirement is that a person can add any provider, with its key, easily.
Today it is a recompile, and the binary says so. Reproduced on 2026-11-21 from
this worktree, one line in the terminal and exit code 2:

```
$ cargo run -q -p aih-cli --locked -- run "say hi" --provider groq
aih run: provider `groq` has no conformance record in this build, so it is refused at startup rather than run unproven; the only provider this build can run is `mock`, a scripted transport with no wire to record (docs/providers.md)
$ echo $?
2
```

The mechanism is not a safety property, it is a coincidence of two jobs sharing
one table. `crates/aih-provider/src/conformance.rs` publishes eight rows:
`mock` (`Scripted`), `[OI]`, `Anthropic`, `DeepSeek`, `vLLM`, `Ollama` and
`llama.cpp` (`Proven`), and `Gemini` (`Unproven`). `conformance::runnable`
admits the `Scripted` row and refuses the other seven - the six `Proven` rows as
`NotRunnable` because this build has no transport for them, and the one
`Unproven` row as `Unproven` because nothing proves it. A name that is not in
the table at all is `Refusal::Unknown`, which is the refusal quoted above.
`Admitted::of` in `crates/aih-cli/src/run.rs` is the caller, and it is a name
lookup wearing a verdict's clothes.

The two jobs are these:

- **Evidence.** What has this build _measured_ about this provider's quirks? A
  recorded fixture per quirk, replayed through the real adapter, answers it.
- **Admission.** May this provider be _called_? That is a question about this
  build's adapter set and the workspace's approved list, and no fixture can
  answer it: a fixture proves a quirk, not the existence of a wire.

Because one table answered both, a provider nobody has written a fixture for is
refused, and a provider with fixtures is refused too because the transport that
would use them is not in this build. The wall is total: `mock` is the only
provider any binary can run.

The field the rule needs already exists and nothing reads it.
`aih_config::ProviderKind` has four variants - `openai`, `anthropic`, `local`,
`mock` - and `[providers.catalog]`'s entry declares `kind: Option<ProviderKind>`.
No crate consults it: it is serialised, re-exported, and dead. So the schema
already says what a provider _is_; the admission path asks what it is _called_.

## Decision

1. **A provider is admitted by its adapter kind, and the check lives in
   `aih-provider`.** Admission asks three questions, and all three are about
   data and about this build's adapter set:
   - does the provider's `[providers.catalog]` entry declare a `kind`;
   - does this build have an adapter for that kind;
   - does `[routing.approved]` list the provider.

   The name is a label. It keys the catalogue, the credentials file and the log
   lines, and it decides nothing. The check is one function in `aih-provider`,
   called by `aih-cli/src/run.rs`, and `conformance::runnable` is deleted rather
   than kept beside it: two functions answering "may this provider be called" is
   two answers waiting to disagree. It lives in the library and not in the CLI
   because the CLI is not the only caller there will be - a daemon routes, and a
   rule that lives in `run.rs` is a rule every later caller re-implements.

   **The kind type is `aih-provider`'s, and the settings layer keeps its own.**
   `aih-provider` cannot see `aih_config::ProviderKind`: its manifest depends on
   `aih-core` and `aih-errors` only, and `scripts/scaffold.py` declares that row
   deliberately, so the settings layer sits above the seam rather than inside
   it. The record takes the option that leaves the seam intact - `aih-provider`
   declares the type it acts on, and the admission function is handed it:

   ```rust
   pub fn admit(
       name: &str,
       kind: Option<AdapterKind>,
       approved: &[String],
   ) -> Result<Admitted, Refusal>
   ```

   `AdapterKind` is `aih-provider`'s own four-variant enum (`Openai`,
   `Anthropic`, `Local`, `Mock`), and it is the set of adapters _this build_
   has, not the set a config file may name. `aih_config::ProviderKind` stays the
   config vocabulary, and the mapping between the two lives in the one caller
   that sees both crates, `aih-cli/src/run.rs`, as an exhaustive match returning
   `Result<AdapterKind, Refusal>`. A new `ProviderKind` variant is therefore a
   compile error at the seam until somebody decides whether this build has an
   adapter for it; the `Err` arm is `Refusal::NoAdapter { kind }`, carrying the
   name the config used, which is how "this build has no `gemini` transport" is
   produced rather than being a variant nobody can reach. That match is also
   where the second of decision 1's three questions is answered, and it is the
   right place for it: "does this build have an adapter for that kind" is a
   question about the mapping, not about a string. No dependency edge and no
   census row changes: `aih-cli` already depends on both crates.

   Two types rather than one moved down into `aih-core`, because they answer
   different questions and their sets are allowed to differ. The config may name
   a kind this build has no adapter for - an old binary, a newer workspace - and
   that has to be a named refusal, not a deserialisation error. One shared type
   would also make adding a config kind an implicit claim that every build
   implements it, which is the claim this decision exists to stop making.

2. **An entry with no `kind` is refused, naming the key.** It is not defaulted
   to `openai`. A default would send a mistyped entry down the reference wire,
   and the first symptom would be a 400 from a provider that speaks another
   protocol - a failure far from its cause. The refusal names the provider and
   the missing key, the way `aih-routing` already refuses an incomplete model
   entry rather than filling in a zero.

3. **An unproven provider is admitted with a conservative capability record,
   and the record is written down.** This is the decision the item proposed and
   it is the decision taken. The record is:

   | field             | value                                                                  |
   | ----------------- | ---------------------------------------------------------------------- |
   | `tools`           | yes                                                                    |
   | `streaming_tools` | yes                                                                    |
   | `parallel_tools`  | no                                                                     |
   | `strict_schema`   | no                                                                     |
   | `json_mode`       | no                                                                     |
   | `reasoning`       | `None`                                                                 |
   | `cache`           | `None`                                                                 |
   | `image_input`     | no                                                                     |
   | `max_output`      | 4096 tokens, the floor this build already uses for an unmeasured model |

   There is no entry field to take a `max_output` from: `ProviderEntry` holds
   `kind`, `base_url` and `default_model`, and `ModelRoute` holds `context` but
   no output limit. So the cell is a number, and it is **4096 tokens**, the value
   `Capability::minimal()` already carries (`crates/aih-provider/src/capability.rs`,
   `max_output: 4_096`). Why that number and not another:
   - **One number already means "nobody measured this"** in this build. A second
     floor would be a second vocabulary an operator has to learn before reading
     `explain`, and the two would drift the first time one of them was tuned.
   - **It is the conservative direction, and the clamp is visible.**
     `Capability::bound_max_output` returns `clamped: true` when a request asks
     for more, so the adapter puts 4096 on the wire _and_ reports that it did: a
     caller learns the limit instead of meeting a silent cut.
   - **It is large enough that the floor does not refuse work.** 4096 tokens is
     a long answer and room for many tool calls, so what it truncates is an
     unusually long turn, and the truncation is reported as a truncated turn.
   - **Not `Capability::reference()`'s 16384.** That number is a hypothesis about
     the [OI] shape and not a measurement, and lending it to an unproven provider
     would make a default look like a measurement - the one failure decision 5
     exists to prevent. Nor a larger round number for the same reason in the
     other direction: a generous default hides the risk and the operator never
     sees the clamp at all.

   Raising the floor is proving the provider, which is decision 4's own trade:
   a number this build will honour beyond 4096 is a number somebody measured, and
   a measurement is a fixture. The catalogue therefore does **not** grow a
   `max_output` key. Such a key would let an entry declare a limit nobody
   measured, and `explain` would have no honest word for it - `measured` would be
   false and `default` would be a value the entry set - which is exactly the
   confusion between a default and a measurement this record is written to
   prevent. It would also land in `crates/aih-config/src/schema.rs`, outside
   P1.21's scope (`crates/aih-provider/src/**`, `run*.rs`, `models.rs`), so the
   decision would name an item that cannot carry it out.

   It is deliberately **not** `Capability::minimal()`, which turns tools off: a
   provider admitted and then unable to call a tool is the same wall one call
   later, with the word "admitted" in front of it. Tools and streaming are on
   because the chat-completions wire streams tool calls by construction; the
   rest are off because each of them is a claim about a provider's spelling that
   nobody has recorded.

   What it costs, stated rather than implied:
   - **No parallel tools.** A turn the model would answer in one round trip
     becomes several, so an unproven provider is slower and spends more prompt
     tokens per task.
   - **No cache accounting.** Every request is charged at full price, so the
     budget over-reports spend on a provider that caches. That is the safe
     direction - it never under-reports - but it makes a caching provider look
     expensive until somebody records a fixture.
   - **No strict schema and no JSON mode.** A task that needs them is refused
     before the request with a typed error naming the feature, so it does not
     run at all on an unproven provider.
   - **No vision.** An image request is refused rather than sent to a provider
     that may silently drop it.
   - **No reasoning control.** The adapter sends no reasoning field, so a task
     that asked for effort gets whatever the provider does by default.
   - **A conservative `max_output`.** The floor is 4096 tokens, so a long answer
     is truncated; the adapter reports the truncation rather than cutting it
     silently, and the only way past 4096 is a fixture that measures the real
     limit, which is decision 4's price paid once more.
   - **The first live call is the experiment.** Nothing in this build has
     measured the provider's quirks, so a quirk failure is discovered by the
     person who added it. That is the price of "add any provider"; the other
     price is "add no provider", which is the refusal quoted above. The
     mitigation is that every default fails safe - a refusal before the request,
     or a charge that is too high - and that `aih models explain` says which
     values are defaults.

4. **The measurement table stays compiled in, and no file can say `Proven`.**
   `Proven` is a claim that a fixture passed. A fixture is code in
   `crates/aih-provider/tests/conformance`, and a test proves the compiled table
   equals what those fixtures produce. Were the table a data file, two things
   would break at once: a hand edit could promote a provider with no fixture
   behind it, and the promotion would be invisible in review, because it is a
   one-word change in a file that looks like configuration. A registry that can
   be edited to say "proven" is a registry that lies.

   What becomes data is the **catalogue**: name, kind, `base_url`,
   `default_model`. That is the split the two jobs wanted. Adding a provider is
   a configuration entry; proving one is a fixture. The table therefore cannot
   grow except by a commit that also adds a fixture, and a commit is read by a
   person.

   `Proven` also stops being a permission. It becomes a measurement whose only
   effect is on what `explain` prints and on which capability record the adapter
   uses. `Failed` stays a refusal, because failing fixtures are evidence
   _against_ a provider, and that is not the same thing as an absence of
   evidence for it.

5. **`aih models explain --provider <name>` prints provenance, not just values.**
   For a provider with no fixtures, every capability line says `default`, and
   the report says so in words: `no fixture in this build: every quirk below is
a default, not a measurement`. The report carries, in this order:
   - the admission decision, and its three inputs: the entry's kind, whether
     this build has an adapter for that kind, and whether `[routing.approved]`
     lists the provider;
   - the conformance verdict, and for `Unproven` the sentence above;
   - one line per capability field, each marked `measured` or `default`;
   - the refusal verbatim, when it refused, because a re-worded refusal is a
     second message to keep in step with the first.

   The word `proven` in its output always names the fixture that proved it. A
   provider with no fixture is never described as proven, and the absence is
   stated rather than left to be inferred from a blank column.

## Consequences

- **P1.21 implements this record.** The items that depend on it are named here
  so a later reader can tell an unbuilt decision from a built one: P1.21 owns
  the admission function, the `AdapterKind` seam and its mapping in `run.rs`,
  the deletion of `conformance::runnable`, the removal or re-documentation of
  `Refusal::Unknown` and `Refusal::NotRunnable`, the conservative record
  including its 4096-token `max_output` floor, and `aih models explain
--provider`.
- **A provider is addable without a recompile.** A catalogue entry with a `kind`
  this build has an adapter for, an approved-list entry, and a credential is the
  whole of it. That is the requirement, and it is now a configuration change.
- **The refusal for a missing adapter names the kind, not the provider.** "This
  build has no `anthropic` transport" is a sentence an operator can act on;
  "provider `claude` is not runnable" is not, because it names the label and
  hides the reason.
- **The transport gap is untouched.** This build ships no HTTP client, so a
  provider admitted here is reachable only through an injected `Transport`.
  R2.7 builds the client and the adapter that uses it. The claim this record
  settles is admission, not connectivity, and the two must not be confused: an
  admitted provider with no transport still cannot answer.
- **`docs/providers.md` stops reading as an allowlist.** P1.21 rewrites it to
  say that the quirk matrix answers "what has been measured", and that admission
  is the catalogue's `kind` plus the approved list.
- **An unproven provider is visibly unproven everywhere it is shown**, in
  `explain`, in the report and in the docs, because the one failure this design
  must not have is an operator believing a default was a measurement.

## Alternatives considered

- **Keep the name check and add `groq` to the table.** Rejected: it makes the
  requirement a table row per provider per build, so "add any provider easily"
  holds for exactly the providers somebody thought of. It also puts a name in
  the table with no fixture behind it, which is the one thing that table exists
  to refuse.
- **Admit everything and drop the table.** Rejected: a provider whose fixtures
  _fail_ would then be admitted, and a failing fixture is evidence against a
  provider. The table's job survives this decision; only its authority over
  admission goes.
- **Make the table a data file, so an operator can add a row.** Rejected: a row
  is a claim about a measurement, and a file that can be edited to say `Proven`
  is a file that eventually will be. What an operator needs to add is a
  _provider_, and that is the catalogue, which is already data.
- **Default an entry with no `kind` to `openai`.** Rejected: silent
  mis-routing, and the failure surfaces as a protocol error far from the
  mistyped key.
- **Give an unproven provider `Capability::minimal()`.** Rejected: it disables
  tools, so the provider is admitted and cannot do the work. The operator reads
  "admitted", then meets the same wall at the first tool call.
- **Keep refusing an unproven provider until a fixture exists.** Rejected by the
  requirement, and its cost is stated in decision 3 rather than hidden: the
  first live call to a new provider is the experiment.
- **Print the conservative record without saying it is conservative.** Rejected:
  an operator who cannot tell a default from a measurement will file the
  difference as a provider bug, and the first thing they will do is widen the
  record by hand - which decision 4 exists to prevent.
