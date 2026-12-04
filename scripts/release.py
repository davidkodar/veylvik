#!/usr/bin/env python3
"""Build, list and sign a Veylvik release the same way every time.

  build TAG --output DIR   clone the tag into a fresh directory, check its version,
                           build its package there (bin/package: x86_64 here, aarch64
                           on the Mac mini), and write the source archive and
                           SHA256SUMS into DIR
  sums DIR                 list every package and the source archive in DIR in
                           SHA256SUMS again (after the Mac mini's package is added)
  sign DIR --key KEY       sign SHA256SUMS with the release key (minisign asks for its
                           passphrase) and check the signature against
                           packaging/release-key.pub

The release key is Klipp's (packaging/release-key.pub holds its public half). See
packaging/RELEASING.md.
"""
import argparse
import hashlib
import os
import platform
import re
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
PUBLIC_KEY = ROOT / "packaging" / "release-key.pub"
PACKAGE = re.compile(r"^veylvik-(?P<version>[0-9][^-]*)-(?P<rel>[0-9]+)-(?P<arch>x86_64|aarch64)\.pkg\.tar\.(zst|xz)$")


def run(*command, cwd=None, env=None):
    print("+", " ".join(str(c) for c in command), flush=True)
    subprocess.run([str(c) for c in command], cwd=cwd, env=env, check=True)


def output(*command, cwd=None):
    return subprocess.run([str(c) for c in command], cwd=cwd, check=True, capture_output=True, text=True).stdout


def version_of(tag):
    if not re.fullmatch(r"v[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z.]+)?", tag):
        raise ValueError(f"{tag} is not a release tag (v1.2.3)")
    return tag[1:]


def release_files(directory):
    names = sorted(p.name for p in directory.iterdir())
    packages = [n for n in names if PACKAGE.match(n)]
    sources = [n for n in names if n.endswith("-source.tar.gz")]
    return packages, sources


def write_sums(directory):
    packages, sources = release_files(directory)
    if not packages or len(sources) != 1:
        raise ValueError(f"{directory} needs at least one package and one source archive")
    versions = {PACKAGE.match(p)["version"] for p in packages}
    arches = [PACKAGE.match(p)["arch"] for p in packages]
    if len(versions) != 1 or len(arches) != len(set(arches)):
        raise ValueError(f"packages of one version, one per architecture: {packages}")
    if sources[0] != f"veylvik-{versions.pop()}-source.tar.gz":
        raise ValueError(f"the source archive does not match the packages: {sources[0]}")
    signature = directory / "SHA256SUMS.minisig"
    if signature.exists():
        raise ValueError("signed already: remove SHA256SUMS.minisig and sign again after listing")
    lines = []
    for name in packages + sources:
        digest = hashlib.sha256((directory / name).read_bytes()).hexdigest()
        lines.append(f"{digest}  {name}\n")
    (directory / "SHA256SUMS").write_text("".join(lines))
    print("".join(lines), end="")
    if "aarch64" not in arches:
        print(f"No aarch64 package in {directory}: x86_64 only so far. Copy the Mac mini's "
              "veylvik-<version>-1-aarch64.pkg.tar.xz here and run `sums` again.")


def build(args):
    version = version_of(args.tag)
    destination = Path(args.output).resolve()
    destination.mkdir(parents=True, exist_ok=True)
    scratch = Path(tempfile.mkdtemp(prefix=f"veylvik-release-{version}-", dir=os.environ.get("TMPDIR")))
    try:
        clone = scratch / "veylvik"
        run("git", "clone", "--quiet", "--branch", args.tag, ROOT, clone)
        if output("git", "status", "--porcelain", cwd=clone).strip():
            raise ValueError("the tag's tree is not clean")
        declared = re.search(r'^version = "([^"]+)"', (clone / "Cargo.toml").read_text(), re.M)[1]
        if declared != version:
            raise ValueError(f"{args.tag} says version {declared}")
        run(clone / "bin" / "package", cwd=clone)
        built = list((clone / "target" / "packages").glob(f"veylvik-{version}-*.pkg.tar.*"))
        if len(built) != 1:
            raise ValueError(f"expected one package, found {built}")
        machine = {"x86_64": "x86_64", "aarch64": "aarch64", "arm64": "aarch64"}[platform.machine()]
        if PACKAGE.match(built[0].name)["arch"] != machine:
            raise ValueError(f"{built[0].name} is not for this machine ({machine})")
        shutil.copy2(built[0], destination / built[0].name)
        if machine == "x86_64":
            archive = destination / f"veylvik-{version}-source.tar.gz"
            with open(archive, "wb") as out:
                subprocess.run(["git", "archive", "--format=tar.gz", f"--prefix=veylvik-{version}/", args.tag],
                               cwd=clone, stdout=out, check=True)
            write_sums(destination)
        else:
            print(f"Built {built[0].name} into {destination}: copy it to the x86_64 build's output and run `sums` there.")
    finally:
        shutil.rmtree(scratch, ignore_errors=True)


def sums(args):
    write_sums(Path(args.directory).resolve())


def sign(args):
    directory = Path(args.directory).resolve()
    key = args.key or os.environ.get("VEYLVIK_MINISIGN_KEY")
    if not key:
        raise ValueError("Give the release's minisign secret key with --key or VEYLVIK_MINISIGN_KEY.")
    sums_file = directory / "SHA256SUMS"
    signature = directory / "SHA256SUMS.minisig"
    packages, _ = release_files(directory)
    version = PACKAGE.match(packages[0])["version"]
    # minisign asks for the key's passphrase itself; nothing here keeps it.
    run("minisign", "-S", "-s", Path(key).expanduser(), "-m", sums_file, "-x", signature, "-t", f"veylvik {version}")
    public = PUBLIC_KEY.read_text().splitlines()[-1].strip()
    try:
        print(output("minisign", "-V", "-P", public, "-m", sums_file, "-x", signature), end="")
    except subprocess.CalledProcessError:
        signature.unlink(missing_ok=True)
        raise ValueError("the signature does not match packaging/release-key.pub: removed it")


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    commands = parser.add_subparsers(dest="command", required=True)
    b = commands.add_parser("build", help="build a tag's release files")
    b.add_argument("tag")
    b.add_argument("--output", required=True)
    b.set_defaults(func=build)
    s = commands.add_parser("sums", help="list a release's files in SHA256SUMS")
    s.add_argument("directory")
    s.set_defaults(func=sums)
    g = commands.add_parser("sign", help="sign SHA256SUMS with the release key")
    g.add_argument("directory")
    g.add_argument("--key", help="the minisign secret key (or VEYLVIK_MINISIGN_KEY)")
    g.set_defaults(func=sign)
    args = parser.parse_args()
    try:
        args.func(args)
    except (ValueError, subprocess.CalledProcessError) as problem:
        print(f"release: {problem}", file=sys.stderr)
        sys.exit(1)


if __name__ == "__main__":
    main()
