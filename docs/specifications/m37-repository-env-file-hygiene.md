# M37 — Repository Environment File Hygiene

**Status:** Implemented; CI verification runs with this change  
**Area:** Repository security and CI policy  
**Parent boundary:** Repository Security Policy and existing local environment-file ignore rules

## Objective

The repository tree contained a tracked root `.env` file even though `.gitignore` already excludes `.env` and `.env.*`, and the project security guidance says not to commit credentials or local environment files. Ignore rules do not untrack files that were committed before the rule existed.

M37 removes the tracked environment file from the current tree and makes this class of mistake a repository-check failure.

## Implementation

- Remove the tracked root `.env` file from the current branch.
- Add a repository CI guard that inspects Git's tracked file list and rejects paths named `.env` or beginning with `.env.`.
- Permit the explicit non-secret template names `.env.example` and `.env.template`.
- Retain the existing `.gitignore` rules for local environment files.

The guard checks tracked paths only; it does not read, print, or upload environment-file contents.

## Security and compatibility

- No runtime code, provider configuration contract, dependency, public API, or SDK behavior changes.
- Removing a file from the current tree does not erase copies from earlier Git commits or forks.
- The removed file's contents were not inspected as part of this change. If it ever contained real credentials, those credentials must be rotated independently; deleting the current copy is not credential revocation.
- This milestone does not rewrite Git history, perform credential rotation, or introduce a general-purpose secret scanner.

## Acceptance criteria

1. The current repository tree contains no tracked `.env` or `.env.*` file other than the explicitly permitted `.env.example` and `.env.template` templates.
2. The repository-check CI job fails and lists offending paths if a disallowed environment file is tracked.
3. The repository-check CI job accepts the two documented template filenames.
4. Existing ignore rules continue to exclude local environment files.
5. Rust, TypeScript, Python, provider, and runtime contracts remain unchanged.

## Verification

The repository-check workflow runs the tracked-path guard on pull requests and pushes to `main`. The change is considered verified only after the corresponding GitHub Actions run completes successfully.
