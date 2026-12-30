# Contributing to Deckprep
Thanks for your interest in making Deckprep better!

## Ways to help
- Report bugs or request features via Issues
- Improve documentation
- Submit pull requests for bugs or small, focused features

## Getting set up
1. Fork and clone the repo.
2. Install prerequisites:
   - Node.js (LTS) and npm
   - Rust toolchain (rustup recommended)
   - Platform dependencies for Tauri (see https://tauri.app/start/)
3. Install and run:sh
```
npm install npm 
run tauri dev
```

## Before you open a PR
- Keep PRs small and focused; one concern per PR.
- Run npm run build and cargo test and make sure both pass.
- Follow the existing code style (TypeScript in src/, Rust in crates/ and src-tauri/).
- Add tests for bug fixes where practical.
- Write a clear PR description: what changed and why.

## Commit style
Short, imperative commit messages (e.g. "Fix waveform rendering on CDJ-3000 export").

## Reporting bugs
Open an issue with:
- Deckprep version and OS
- Steps to reproduce
- Expected vs. actual behaviour
- Console/Rust backtrace if available

## Licensing
By contributing, you agree your contributions are licensed under the MIT License.

```
# Security Policy

## Supported versions
Only the latest release receives security updates.

## Reporting a vulnerability
Please do **not** open a public issue for security problems.
Use GitHub's private vulnerability reporting (Security > Report a vulnerability),
or contact the maintainer directly via a GitHub security advisory.

Include:
- Description of the issue and potential impact
- Steps to reproduce
- Affected version(s)

You should receive a response within a few days. Please avoid public disclosure
until a fix is released.

## Scope notes
Deckprep reads local music libraries and writes to USB media. File handling
(parsing third-party library exports, audio files) is considered in scope.
```
