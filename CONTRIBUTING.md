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
