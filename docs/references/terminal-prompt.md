# Terminal prompt snapshot

Generated from automata_runtime.automata_api.prompt_text(); do not edit.

Python terminals expose the pre-bound `automata` package.
Call canonical automata.<module>.<tool> functions without identity arguments.
## Implicit defaults
- The automata root is pre-bound and permission-scoped; modules load lazily and explicit import is harmless.
- terminal run/read/wait omit id default to main; fs list, git paths and knowledge root default to the session workspace/repository root.
- A run returns its last expression value; stdout/stderr/exception are captured, bounded and artifacted without manual print or truncation.
- fs.edit performs an atomic write, formatter/lint pass, bounded diff summary and semantic diff event in one call; derived knowledge state is marked stale and refreshed automatically after workspace mutations.
- Host tool call ids provide idempotency; no request_id argument is accepted.
- A terminal run that yields running auto-subscribes the caller for one completion notification; no redundant notify is needed.
- Compaction snapshots restore the terminal snapshot and tool catalog; terminal purpose is optional with a stable fallback label.
- Shell/process refusals name the correct automata tool or the direct-argv program terminal.
## Explicit non-implicit rules
- Explicit id, path and scope arguments override every default.
- Unknown terminal ids fail with a typed error and are never auto-created.
- Never auto-restart, auto-retry or auto-run tests; irreversible actions such as terminate, delete, move, commit and program start remain explicit.
## automata.fs
- automata.fs.list: List one directory in the workspace through the daemon bridge.
- automata.fs.read: Read a bounded slice of one workspace text file.
- automata.fs.write: Write a workspace text file through permission checks.
- automata.fs.edit: Replace bounded occurrences of text in a workspace file.
- automata.fs.delete: Delete a workspace file or directory through permission checks.
- automata.fs.move: Move a workspace file or directory.
- automata.fs.stat: Return bounded metadata for one workspace path.
## automata.git
- automata.git.repo_info: Report repository top level, branch, HEAD, upstream and in-progress operation.
- automata.git.status: Report structured staged, unstaged, untracked and conflicted paths.
- automata.git.log: List commits newest first with author, time and parents.
- automata.git.diff: Show a bounded patch for commits or the worktree.
- automata.git.show: Show one commit metadata and bounded patch.
- automata.git.branch_list: List local branches with head, upstream and checked-out worktree.
- automata.git.worktree_list: List registered worktrees with branch, detach, lock and managed flags.
- automata.git.stage: Stage explicit workspace-relative paths with literal pathspecs.
- automata.git.commit: Create a normal commit so project hooks and signing apply.
- automata.git.branch_create: Create a local branch from a validated commit without switching.
- automata.git.branch_delete: Delete a fully merged, unchecked-out local branch.
- automata.git.merge: Merge a branch into a clean worktree, leaving conflicts with paths.
- automata.git.worktree_create: Create a linked worktree under .automata/worktrees.
- automata.git.worktree_remove: Remove a clean managed worktree, optionally deleting its merged branch.
## automata.knowledge
- automata.knowledge.status: Report index coverage, freshness, target kinds, graph edge counts and revision.
- automata.knowledge.search: Find pointer targets for query aspects or a bug/crash report.
- automata.knowledge.resolve_many: Resolve exact symbol names to compact pointer targets in one call.
- automata.knowledge.node: Read one target's compact one-hop graph links and metadata.
- automata.knowledge.outline: List bounded INDEX/directory/file child pointers for orientation.
- automata.knowledge.refresh: Incrementally refresh the workspace knowledge index and graph edges.
## automata.todo
- automata.todo.list_items: Return the session todolist with counts, active id and derived readiness.
- automata.todo.show_item: Return one todo item with derived readiness.
- automata.todo.add_item: Add one todo item.
- automata.todo.update_item: Update todo item content before it is started.
- automata.todo.start_item: Start one ready todo item and freeze its contract.
- automata.todo.block_item: Mark the active todo item blocked.
- automata.todo.unblock_item: Return a blocked todo item to open.
- automata.todo.complete_item: Complete the active todo item after checks or judgement.
- automata.todo.cancel_item: Cancel one todo item.
## automata.workspace
- automata.workspace.info: Report workspace root, marker, vault layout and project registry summary.
- automata.workspace.validate: Validate the project registry and return structured errors and projects.
- automata.workspace.list_projects: List validated projects declared in the workspace registry.
- automata.workspace.show_project: Show one project with resolved root, source file and dependencies.
- automata.workspace.resolve_path: Resolve a workspace-relative path and attribute it to its deepest project.
- automata.workspace.init: Create or repair the .automata marker and vault folders idempotently.
- automata.workspace.add_project: Validate and add a project as a registry fragment.
- automata.workspace.update_project: Update a project declaration with full prospective validation.
- automata.workspace.remove_project: Remove a project declaration without deleting project files.
## automata.terminal
- automata.terminal.create: Create a sibling terminal.
- automata.terminal.start: Start a direct-argv program terminal.
- automata.terminal.run: Run Python code in a terminal.
- automata.terminal.read: Read bounded terminal output from a cursor.
- automata.terminal.wait: Wait for terminal state or output at a cursor.
- automata.terminal.notify: Register a bounded notification subscription.
- automata.terminal.status: Read one terminal status projection.
- automata.terminal.list: List visible terminals for the caller.
- automata.terminal.interrupt: Interrupt the active run.
- automata.terminal.terminate: Retire a terminal into a tombstone.
- automata.terminal.update: Update terminal purpose metadata.
## automata.environment
- automata.environment.prepare: Prepare and cache a named classic Nix environment profile.
