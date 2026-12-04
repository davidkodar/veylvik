# Install from source on Arch-based distributions

This builds a `veylvik-git` pacman package from the checkout it sits in, for an
up-to-date **x86_64 or aarch64 Arch or Arch-based** system (Omarchy included).
Ready-built packages for each release are on the
[releases page](https://github.com/davidkodar/veylvik/releases); the main README
shows how to check and install one.

## Before starting

- A working Vulkan driver is required: NVIDIA, AMD and Intel use their
  distribution drivers (`vulkan-icd-loader` alone is not a driver).
  `vulkaninfo --summary` (from `vulkan-tools`) checks it.
- Use your normal user account; `makepkg` must not run as root and asks for sudo
  to install dependencies. Arch's [makepkg guide](https://wiki.archlinux.org/title/Makepkg)
  needs `base-devel`.
- The build takes a few GB of disk and about 10 to 15 minutes on a fast desktop.
  Set `CARGO_BUILD_JOBS` to limit how many compiler jobs run at once.

## Install

```bash
sudo pacman -S --needed base-devel git
git clone https://github.com/davidkodar/veylvik.git
cd veylvik/packaging
makepkg -si
```

It builds `veylvik` (command line and MCP server) and `veylvik-studio` (the
editor) into the checkout's `target/` directory and installs them with a
launcher entry and **Open with Veylvik** for `.veylvik` projects. It replaces a
release package (`veylvik`), and a release package replaces it.

## Update

```bash
cd veylvik && git pull && cd packaging && makepkg -si
```
