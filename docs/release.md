# Release Cortex

From the root of a clean checkout, enter `nix develop` and run `just ci`.
This builds a test archive in `dist/`, extracts it, checks the version and
skills, then imports and recalls a fictional note in a temporary store.
The test archive uses the development toolchain. Never upload it.

Keep the workspace version at `0.0.0`. Choose a new tag such as `v0.1.0`
on a commit with green CI. Review the archive, dependency licenses and
third-party notices before publishing. Write release notes by hand and
publish a GitHub Release. Pushing a tag alone does not start distribution.

GitHub builds native archives on Apple Silicon and Linux x86_64 and
ARM64 with rustup. The tag supplies the version in temporary copies of
the manifests. The Nix job checks the tagged GitHub source archive.
After all builds pass, the upload job attaches three tarballs and their
SHA-256 files. A failed job can leave a published release without assets.
Rerun the workflow to replace the assets without changing the notes.

Verify each checksum and compare `akasha-cortex --version` with the tag without
its leading `v`. Check that the archive contains both skills and no
models, dictionaries or databases. The checksums detect corruption.
They do not authenticate the publisher. The workflow does not sign or
notarize binaries or publish crates.
