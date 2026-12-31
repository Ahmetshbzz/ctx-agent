#!/usr/bin/env bash
# ctx kurulum betiği: önce yayımlanmış binary, yoksa kaynaktan derler.
set -euo pipefail

REPO="${CTX_REPO:-Ahmetshbzz/ctx-agent}"
VERSION="${CTX_VERSION:-latest}"
PREFIX="${CTX_PREFIX:-$HOME/.local/bin}"
TARGET=""

need() {
  command -v "$1" >/dev/null 2>&1 || {
    echo "missing required command: $1" >&2
    exit 1
  }
}

detect_target() {
  local os arch
  os="$(uname -s | tr '[:upper:]' '[:lower:]')"
  arch="$(uname -m)"
  case "$os" in
    linux) os="unknown-linux-gnu" ;;
    darwin) os="apple-darwin" ;;
    *) os="" ;;
  esac
  case "$arch" in
    x86_64 | amd64) arch="x86_64" ;;
    arm64 | aarch64) arch="aarch64" ;;
    *) arch="" ;;
  esac
  if [[ -n "$os" && -n "$arch" ]]; then
    TARGET="${arch}-${os}"
  fi
}

install_from_release() {
  [[ -n "$TARGET" ]] || return 1
  need curl
  local tag url tmp
  if [[ "$VERSION" == "latest" ]]; then
    tag="$(curl -fsSL "https://api.github.com/repos/${REPO}/releases/latest" | sed -n 's/.*"tag_name": *"\([^"]*\)".*/\1/p' | head -n1)"
  else
    tag="$VERSION"
  fi
  [[ -n "$tag" ]] || return 1
  url="https://github.com/${REPO}/releases/download/${tag}/ctx-${TARGET}"
  tmp="$(mktemp)"
  if curl -fsSL "$url" -o "$tmp"; then
    mkdir -p "$PREFIX"
    install -m 0755 "$tmp" "$PREFIX/ctx"
    rm -f "$tmp"
    echo "installed $PREFIX/ctx from $tag"
    return 0
  fi
  rm -f "$tmp"
  return 1
}

install_from_source() {
  need cargo
  mkdir -p "$PREFIX"
  if [[ -f Cargo.toml ]] && grep -q '^name = "ctx"' Cargo.toml; then
    cargo build --release --locked
    install -m 0755 target/release/ctx "$PREFIX/ctx"
  else
    cargo install --git "https://github.com/${REPO}.git" --locked --root "${PREFIX%/bin}"
  fi
  echo "installed $PREFIX/ctx from source"
}

detect_target
if [[ "${CTX_FROM_SOURCE:-0}" == "1" ]] || ! install_from_release; then
  install_from_source
fi

echo "add $PREFIX to PATH if needed, then run: ctx init"
