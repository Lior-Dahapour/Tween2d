# Contributing

## Before you start

- For anything bigger than a small fix, open an issue first, so we agree on it before you write it.
- `CLAUDE.md` holds the code rules, for people and AI tools alike.
- A change is done when these pass:

  ```sh
  cargo build --workspace
  cargo test --workspace
  cargo clippy --workspace --all-targets -- -D warnings
  cargo fmt --all
  cargo deny check
  ```

- Tests that draw need a real GPU, so they are off by default. If you change rendering, run them:

  ```sh
  cargo test --workspace -- --ignored
  ```

## Where things are

| Folder | What it is |
|---|---|
| `crates/tween2d_core` | the math the others share |
| `crates/runtime/tween2d_bevy` | what a game adds: the Bevy plugins |
| `crates/plugins/tween2d_skeleton` | skeletons, skins and clips |
| `crates/plugins/tween2d_skeleton/asset` | loads and saves the files games use |
| `crates/plugins/tween2d_skeleton/render` | draws them |
| `crates/plugins/tween2d_skeleton/sql` | their tables in a project file |
| `crates/plugins/tween2d_skeleton/cli` | their part of `tween2d export` |
| `crates/plugins/tween2d_render` | images on the GPU, shared by every plugin that draws |
| `crates/plugins/tween2d_sql` | opens a project file |
| `crates/plugins/tween2d_cli` | the `tween2d` command |
| `crates/tween2d_test_gpu` | only for tests: a fake GPU, so most render tests run on any machine |

## Why it is built this way

- **Why SQL for projects?**
  - **Relationships.** This is the big win. Who owns this mesh? Which skins use this image? Which
    clips move this bone? Each is one query:

    ```sql
    SELECT clips.name FROM skeletons
    JOIN bones ON bones.skeleton = skeletons.id
    JOIN timelines ON timelines.bone = bones.id
    JOIN clips ON clips.id = timelines.clip
    WHERE skeletons.name = 'knight' AND bones.name = 'chest';
    ```

  - **No broken links.** A bone that a mesh follows can't be deleted.
  - **Small saves.** SQLite writes only what changed, and we get that for free.
  - **Made for AI.** AI tools already write SQL well. They can search a project, change it, or
    bring your files over from another runtime, with no new API to learn.
  - **The problem: Git.** A project is one binary file, so Git can't show what changed in it or
    merge two people's work. The plan is event sourcing, as part of the editor: it will keep every
    change made in it as a small event, and Git can merge those.
  - **Is it okay to write SQL directly?** Today, yes: it is the way to work, for you and your AI
    tool. Once there is an editor, changes should go through it (a direct write leaves no event,
    so it would be unsafe to merge in Git). If you work alone, you may not mind.
- **Why don't games read SQL?** They only read. The export checks everything once and writes
  small packed files, so a game doesn't carry SQLite.
- **Why a file per skin and clip?** A game with thousands of skins loads only those on screen.

## The editor needs a lead

The editor is not planned for now. If you want to take control of this task and start building
it, please open an issue.

## License

What you contribute is under the same two licenses as Tween2d, MIT and Apache-2.0.

## Using AI

It's okay to use AI. These rules cover what you push, not how you got there.

1. **You are the author.** Commits don't mention AI: no `Co-Authored-By` lines for AI tools.
   What you push is yours, and you answer for it. If you used AI, say so in one line at the end
   of the PR description, with the tool and what you used it for (e.g. "AI: Claude, for docs and
   the first draft of the tests").
2. **You understand every line.** You must be able to explain any line of your PR in review
   without asking the AI. "The AI wrote it" is not an answer. If you can't explain a line, take
   it out. That includes comments and docs: check that each one is true and short, and says why
   (see `CLAUDE.md`, Code style).
3. **Math comes with a proof.** If your code approximates (it has a step size, an iteration
   count, a tolerance or a truncated series, or it solves a PDE or ODE), or uses a formula you
   derived yourself, attach a PDF to the PR that derives it: where it comes from, what it
   assumes, and its error and stability where they apply. Cite the paper or book it comes from.
   Exact operations such as a lerp, a dot product or anything glam already has need no PDF.
4. **Check every source.** AI makes up papers, crate functions and Bevy APIs. Open each
   reference yourself before you rely on it or cite it.
5. **Licenses apply to AI output too.** If generated code looks copied from another project,
   find the source and check its license (see `CLAUDE.md`, Licenses). Code from projects that
   aren't under a permissive license can't come in.
6. **Tests check behavior, not the code.** Don't let AI change a test to make it pass, or write
   tests that repeat the formula under test. Check against an independent source.
7. **Numbers are measured by you.** Benchmark results in a PR come from running the benchmarks
   yourself, before and after the change, never from an AI's estimate.
8. **Keep PRs small.** One logical change per PR, small enough to review in one sitting. A large
   generated PR will be sent back to be split.
9. **Talk to us yourself.** Write PR descriptions, issues and review replies in your own words.
   AI for grammar or translation is fine; pasting its answer to a reviewer's question is not.
10. **No unattended bots.** Don't run agents that open PRs or post comments on their own.
