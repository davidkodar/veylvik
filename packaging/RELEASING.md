# Making a release

1. **Version and format.** Set `version` in `Cargo.toml` (and `Cargo.lock`),
   `pkgver` in `pkgbuild/PKGBUILD` and the package name in the README and the
   reference. Write the release's format fixtures once
   (`FORMAT_FIXTURES=1 cargo test -p veylvik-document --test format -- --ignored write_this_versions_files`,
   see [docs/format.md](../docs/format.md)).
2. **Checks.** `cargo fmt --all --check`, clippy, the unit tests and the GPU
   tests must all pass. Commit `Release X.Y.Z`, then make and push the annotated
   tag `vX.Y.Z`.
3. **x86_64**, on this machine:

   ```bash
   python3 scripts/release.py build vX.Y.Z --output target/releases/X.Y.Z
   ```

   It clones the tag into a fresh directory, checks its version and builds the
   package there with `bin/package`, then writes the source archive and
   `SHA256SUMS` into the output.
4. **aarch64**, on the Mac mini (Arch Linux ARM under Asahi), from a clone with
   the tag fetched:

   ```bash
   git fetch --tags origin
   python3 scripts/release.py build vX.Y.Z --output target/releases/X.Y.Z-aarch64
   ```

   Copy its `veylvik-X.Y.Z-1-aarch64.pkg.tar.xz` into the x86_64 output and list
   it: `python3 scripts/release.py sums target/releases/X.Y.Z`.
5. **Sign**, on the machine that holds the release key (Klipp's minisign key;
   its public half is [release-key.pub](release-key.pub)). minisign asks for the
   passphrase; nothing keeps it:

   ```bash
   python3 scripts/release.py sign target/releases/X.Y.Z --key ~/.minisign/klipp-release.key
   ```

   The script checks the signature against `release-key.pub` and removes it if
   it does not match.
6. **Publish** the GitHub release from the tag with the packages, the source
   archive, `SHA256SUMS` and `SHA256SUMS.minisig`. OmaStore installs from the
   latest published stable release as [omastore.toml](../omastore.toml) names
   its files; renaming a package means changing that file with it. Check:
   `omastore index davidkodar/veylvik && omastore show davidkodar/veylvik`
   shows the new version and `installable: true`.
