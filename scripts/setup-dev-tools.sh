#!/usr/bin/env bash
# Installs and verifies all local development tools required by Vinyl Tracker.
#
# Supported platforms: macOS (Homebrew) and Linux (apt, dnf or pacman).
# The script is idempotent: tools that are already available are left untouched.
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT_DIR"
export PATH="$HOME/.local/bin:$PATH"

CHECK_ONLY=false
PROJECT_SETUP=true
SKIP_DOCKER=false

PLATFORM=""
PKG_MANAGER="none"
APT_UPDATED=false
MISSING=0

usage() {
  cat <<'EOF'
Usage: ./scripts/setup-dev-tools.sh [options]

Installs all local development tools required by Vinyl Tracker:
  git, curl, jq, OpenSSL, GitHub CLI (gh), mkcert, Docker + Compose
  (OrbStack on macOS), the Rust toolchain pinned in rust-toolchain.toml (with rustfmt, clippy,
  llvm-tools-preview), cargo-llvm-cov, Node.js 24 (via nvm), npm and the
  Playwright Chromium browser.

Additionally prepares the local project unless --no-project is given:
  .env (copied from .env.example), local HTTPS certificates in certs/,
  frontend/node_modules (npm ci) and the Playwright Chromium browser.

Options:
  --check         Only verify that all tools are available; do not install anything.
  --no-project    Skip .env, certificates, npm dependencies and Playwright setup.
  --skip-docker   Do not install or check Docker / Docker Compose.
  -h, --help      Show this help.

Examples:
  ./scripts/setup-dev-tools.sh
  ./scripts/setup-dev-tools.sh --check
  ./scripts/setup-dev-tools.sh --no-project
EOF
}

log() {
  printf '\033[1;34m==>\033[0m %s\n' "$*"
}

warn() {
  printf '\033[1;33mWARNING:\033[0m %s\n' "$*" >&2
}

die() {
  printf '\033[1;31mERROR:\033[0m %s\n' "$*" >&2
  exit 1
}

have() {
  command -v "$1" >/dev/null 2>&1
}

detect_platform() {
  case "$(uname -s)" in
    Darwin)
      PLATFORM="macos"
      ;;
    Linux)
      PLATFORM="linux"
      if have apt-get; then
        PKG_MANAGER="apt"
      elif have dnf; then
        PKG_MANAGER="dnf"
      elif have pacman; then
        PKG_MANAGER="pacman"
      fi
      ;;
    *)
      die "Unsupported operating system: $(uname -s). Supported: macOS and Linux."
      ;;
  esac
}

run_privileged() {
  if [[ "${EUID}" -eq 0 ]]; then
    "$@"
  elif have sudo; then
    sudo "$@"
  else
    die "Administrator privileges are required to run: $*"
  fi
}

apt_install() {
  if [[ "$APT_UPDATED" != true ]]; then
    run_privileged env DEBIAN_FRONTEND=noninteractive apt-get update -qq || return 1
    APT_UPDATED=true
  fi
  run_privileged env DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends "$@"
}

dnf_install() {
  run_privileged dnf install -y "$@"
}

pacman_install() {
  run_privileged pacman -Sy --needed --noconfirm "$@"
}

ensure_brew() {
  if [[ -x /opt/homebrew/bin/brew ]]; then
    eval "$(/opt/homebrew/bin/brew shellenv)"
  elif [[ -x /usr/local/bin/brew ]]; then
    eval "$(/usr/local/bin/brew shellenv)"
  fi
  if ! have brew; then
    log "Installing Homebrew ..."
    /bin/bash -c "$(curl -fsSL https://raw.githubusercontent.com/Homebrew/install/HEAD/install.sh)"
    if [[ -x /opt/homebrew/bin/brew ]]; then
      eval "$(/opt/homebrew/bin/brew shellenv)"
    elif [[ -x /usr/local/bin/brew ]]; then
      eval "$(/usr/local/bin/brew shellenv)"
    fi
  fi
  have brew || die "Homebrew could not be installed."
}

ensure_tool() {
  local cmd="$1"
  local brew_pkg="$2"
  local apt_pkg="$3"
  local dnf_pkg="$4"
  local pacman_pkg="$5"

  if have "$cmd"; then
    log "$cmd is already installed."
    return 0
  fi

  log "Installing $cmd ..."
  case "$PLATFORM" in
    macos)
      brew install "$brew_pkg"
      ;;
    linux)
      case "$PKG_MANAGER" in
        apt) apt_install "$apt_pkg" ;;
        dnf) dnf_install "$dnf_pkg" ;;
        pacman) pacman_install "$pacman_pkg" ;;
        *) die "No supported package manager found to install $cmd." ;;
      esac
      ;;
  esac
  have "$cmd" || die "Installation of $cmd failed."
}

ensure_openssl() {
  if have openssl; then
    log "openssl is already installed."
    return 0
  fi
  if [[ "$PLATFORM" == macos ]]; then
    brew install openssl@3
    export PATH="$(brew --prefix openssl@3)/bin:$PATH"
  else
    case "$PKG_MANAGER" in
      apt) apt_install openssl ;;
      dnf) dnf_install openssl ;;
      pacman) pacman_install openssl ;;
      *) die "No supported package manager found to install openssl." ;;
    esac
  fi
  have openssl || die "Installation of openssl failed."
}

install_gh_release() {
  local os arch tag version tmp url
  case "$PLATFORM" in
    macos) os="macOS" ;;
    linux) os="linux" ;;
  esac
  case "$(uname -m)" in
    x86_64|amd64) arch="amd64" ;;
    arm64|aarch64) arch="arm64" ;;
    *) die "Unsupported CPU architecture for GitHub CLI: $(uname -m)" ;;
  esac

  tag="$(curl -fsSL https://api.github.com/repos/cli/cli/releases/latest | jq -r '.tag_name // empty')"
  [[ -n "$tag" ]] || die "Could not determine the latest GitHub CLI release."
  version="${tag#v}"
  url="https://github.com/cli/cli/releases/download/${tag}/gh_${version}_${os}_${arch}.tar.gz"
  tmp="$(mktemp -d)"
  log "Downloading GitHub CLI ${tag} ..."
  curl -fsSL "$url" -o "$tmp/gh.tar.gz"
  tar -xzf "$tmp/gh.tar.gz" -C "$tmp"
  mkdir -p "$HOME/.local/bin"
  install -m 0755 "$tmp/gh_${version}_${os}_${arch}/bin/gh" "$HOME/.local/bin/gh"
  rm -rf "$tmp"
}

ensure_gh() {
  if have gh; then
    log "gh is already installed."
    return 0
  fi
  log "Installing GitHub CLI (gh) ..."
  if [[ "$PLATFORM" == macos ]]; then
    brew install gh
  else
    case "$PKG_MANAGER" in
      apt) apt_install gh || install_gh_release ;;
      dnf) dnf_install gh || install_gh_release ;;
      pacman) pacman_install github-cli || install_gh_release ;;
      *) install_gh_release ;;
    esac
  fi
  have gh || die "Installation of GitHub CLI failed."
}

install_mkcert_release() {
  local arch url
  case "$(uname -m)" in
    x86_64|amd64) arch="amd64" ;;
    arm64|aarch64) arch="arm64" ;;
    armv7l) arch="arm" ;;
    *) die "Unsupported CPU architecture for mkcert: $(uname -m)" ;;
  esac

  url="https://github.com/FiloSottile/mkcert/releases/download/v1.4.4/mkcert-v1.4.4-linux-${arch}"
  mkdir -p "$HOME/.local/bin"
  log "Downloading mkcert v1.4.4 ..."
  curl -fsSL "$url" -o "$HOME/.local/bin/mkcert"
  chmod +x "$HOME/.local/bin/mkcert"
}

ensure_mkcert() {
  if ! have mkcert; then
    log "Installing mkcert ..."
    if [[ "$PLATFORM" == macos ]]; then
      brew install mkcert
    else
      case "$PKG_MANAGER" in
        apt) apt_install mkcert || install_mkcert_release ;;
        dnf) dnf_install mkcert || install_mkcert_release ;;
        pacman) pacman_install mkcert || install_mkcert_release ;;
        *) install_mkcert_release ;;
      esac
    fi
  else
    log "mkcert is already installed."
  fi
  have mkcert || die "Installation of mkcert failed."

  if [[ ! -f "$(mkcert -CAROOT)/rootCA.pem" ]]; then
    log "Installing the local mkcert CA ..."
    mkcert -install || warn "Could not install the mkcert CA automatically. Run 'mkcert -install' manually."
  fi
}

install_compose_plugin() {
  local arch url
  case "$(uname -m)" in
    x86_64|amd64) arch="x86_64" ;;
    arm64|aarch64) arch="aarch64" ;;
    *) die "Unsupported CPU architecture for Docker Compose: $(uname -m)" ;;
  esac

  url="https://github.com/docker/compose/releases/latest/download/docker-compose-linux-${arch}"
  mkdir -p "$HOME/.docker/cli-plugins"
  log "Downloading Docker Compose plugin ..."
  curl -fsSL "$url" -o "$HOME/.docker/cli-plugins/docker-compose"
  chmod +x "$HOME/.docker/cli-plugins/docker-compose"
}

setup_macos_orbstack_env() {
  [[ "$PLATFORM" == macos ]] || return 0
  local dir
  for dir in \
    /Applications/OrbStack.app/Contents/MacOS/xbin \
    /Applications/OrbStack.app/Contents/MacOS/bin \
    "$HOME/.orbstack/bin"; do
    if [[ -d "$dir" ]]; then
      case ":$PATH:" in
        *":$dir:"*) ;;
        *) export PATH="$dir:$PATH" ;;
      esac
    fi
  done
}

setup_macos_env() {
  [[ "$PLATFORM" == macos ]] || return 0
  if ! have brew && [[ -x /opt/homebrew/bin/brew ]]; then
    eval "$(/opt/homebrew/bin/brew shellenv)"
  elif ! have brew && [[ -x /usr/local/bin/brew ]]; then
    eval "$(/usr/local/bin/brew shellenv)"
  fi
  setup_macos_orbstack_env
}

setup_orbstack_cli_links() {
  local xbin="/Applications/OrbStack.app/Contents/MacOS/xbin"
  [[ -d "$xbin" ]] || return 0
  mkdir -p "$HOME/.orbstack/bin"
  local tool
  for tool in docker docker-compose docker-buildx docker-credential-osxkeychain kubectl; do
    if [[ -x "$xbin/$tool" ]]; then
      ln -sfn "$xbin/$tool" "$HOME/.orbstack/bin/$tool"
    fi
  done

  local profile line
  line='export PATH="$HOME/.orbstack/bin:$PATH"'
  for profile in "$HOME/.zprofile" "$HOME/.zshrc" "$HOME/.bash_profile" "$HOME/.profile"; do
    if [[ -f "$profile" ]] && ! grep -Fq '.orbstack/bin' "$profile"; then
      printf '\n# OrbStack CLI\n%s\n' "$line" >> "$profile"
    fi
  done
  if [[ ! -f "$HOME/.zprofile" && ! -f "$HOME/.zshrc" && ! -f "$HOME/.bash_profile" && ! -f "$HOME/.profile" ]]; then
    printf '# OrbStack CLI\n%s\n' "$line" > "$HOME/.profile"
  fi
  setup_macos_orbstack_env
}

link_orbstack_compose_plugin() {
  mkdir -p "$HOME/.docker/cli-plugins"
  local name plugin link
  for name in docker-compose docker-buildx; do
    plugin="/Applications/OrbStack.app/Contents/MacOS/xbin/$name"
    link="$HOME/.docker/cli-plugins/$name"
    [[ -x "$plugin" ]] || continue
    if [[ -e "$link" && ! -L "$link" ]]; then
      continue
    fi
    ln -sfn "$plugin" "$link" 2>/dev/null || true
  done
}

ensure_docker() {
  if [[ "$SKIP_DOCKER" == true ]]; then
    log "Skipping Docker setup (--skip-docker)."
    return 0
  fi

  if [[ "$PLATFORM" == macos ]]; then
    setup_macos_orbstack_env
    if [[ ! -x /Applications/OrbStack.app/Contents/MacOS/bin/orbctl ]] && ! have orbctl; then
      log "Installing OrbStack ..."
      if ! brew list --cask orbstack >/dev/null 2>&1; then
        brew install --cask orbstack
      fi
      setup_macos_orbstack_env
    fi

    local orbctl_cmd=""
    if have orbctl; then
      orbctl_cmd="orbctl"
    elif [[ -x /Applications/OrbStack.app/Contents/MacOS/bin/orbctl ]]; then
      orbctl_cmd="/Applications/OrbStack.app/Contents/MacOS/bin/orbctl"
    fi
    [[ -n "$orbctl_cmd" ]] || die "OrbStack installation failed. Install it manually from https://orbstack.dev/."

    if ! "$orbctl_cmd" status >/dev/null 2>&1; then
      log "Starting OrbStack ..."
      "$orbctl_cmd" start || die "OrbStack could not be started. Open the OrbStack app once and retry."
    fi
    setup_orbstack_cli_links
    link_orbstack_compose_plugin
    if ! have docker || ! docker compose version >/dev/null 2>&1; then
      die "OrbStack CLI is not working. Run 'orbctl doctor' and retry."
    fi
    return 0
  fi

  if ! have docker; then
    log "Installing Docker Engine ..."
    case "$PKG_MANAGER" in
      apt) apt_install docker.io || die "Could not install Docker Engine." ;;
      dnf) dnf_install moby-engine || dnf_install docker || die "Could not install Docker Engine." ;;
      pacman) pacman_install docker || die "Could not install Docker Engine." ;;
      *) die "No supported package manager found to install Docker Engine. Install Docker manually." ;;
    esac
  else
    log "docker is already installed."
  fi

  if ! docker compose version >/dev/null 2>&1; then
    log "Installing Docker Compose plugin ..."
    case "$PKG_MANAGER" in
      apt) apt_install docker-compose-v2 || apt_install docker-compose-plugin || install_compose_plugin ;;
      dnf) dnf_install docker-compose-plugin || dnf_install docker-compose || install_compose_plugin ;;
      pacman) pacman_install docker-compose || install_compose_plugin ;;
      *) install_compose_plugin ;;
    esac
  fi
  have docker || die "Docker installation failed."
  if ! docker compose version >/dev/null 2>&1; then
    die "Docker Compose plugin could not be installed."
  fi

  if have systemctl; then
    run_privileged systemctl enable --now docker || warn "Could not start the Docker service automatically."
  fi
  if [[ "${EUID}" -ne 0 ]] && ! id -nG "$USER" 2>/dev/null | grep -qw docker; then
    if have usermod; then
      if run_privileged usermod -aG docker "$USER"; then
        warn "Added $USER to the docker group. Log out and back in (or run 'newgrp docker') before using Docker without sudo."
      else
        warn "Could not add $USER to the docker group. Run 'sudo usermod -aG docker $USER' manually."
      fi
    fi
  fi
}

node_major() {
  node -p 'process.versions.node.split(".")[0]' 2>/dev/null || true
}

load_nvm() {
  export NVM_DIR="${NVM_DIR:-$HOME/.nvm}"
  if [[ -s "$NVM_DIR/nvm.sh" ]]; then
    set +u
    # shellcheck disable=SC1090
    . "$NVM_DIR/nvm.sh"
    set -u
  fi
}

ensure_node() {
  load_nvm
  local nvm_dir="$NVM_DIR"
  local major
  major="$(node_major)"
  if [[ "$major" == "24" ]]; then
    log "Node.js $(node --version) is already installed."
    return 0
  fi

  log "Installing Node.js 24 via nvm ..."
  if [[ ! -s "$nvm_dir/nvm.sh" ]]; then
    curl -fsSL https://raw.githubusercontent.com/nvm-sh/nvm/v0.40.3/install.sh | bash
    set +u
    # shellcheck disable=SC1090
    . "$nvm_dir/nvm.sh"
    set -u
  fi
  set +u
  nvm install 24
  nvm alias default 24 >/dev/null
  nvm use 24 >/dev/null
  set -u

  major="$(node_major)"
  [[ "$major" == "24" ]] || die "Node.js 24 could not be activated (found: $(node --version 2>/dev/null || echo none))."
  log "Node.js $(node --version) and npm $(npm --version) are ready."
}

pinned_rust_version() {
  awk -F'"' '/^channel = / { print $2; exit }' "$ROOT_DIR/rust-toolchain.toml"
}

ensure_rust() {
  export CARGO_HOME="${CARGO_HOME:-$HOME/.cargo}"
  export RUSTUP_HOME="${RUSTUP_HOME:-$HOME/.rustup}"
  if [[ -f "$CARGO_HOME/env" ]]; then
    # shellcheck disable=SC1090
    . "$CARGO_HOME/env"
  fi

  if ! have rustup; then
    log "Installing rustup ..."
    curl --proto '=https' --tlsv1.2 -fsSL https://sh.rustup.rs | \
      sh -s -- -y --profile minimal --default-toolchain none
    # shellcheck disable=SC1090
    . "$CARGO_HOME/env"
  fi
  have rustup || die "rustup could not be installed."

  local pinned
  pinned="$(pinned_rust_version)"
  [[ -n "$pinned" ]] || die "Could not read the pinned Rust channel from rust-toolchain.toml."

  log "Installing Rust $pinned with rustfmt, clippy and llvm-tools-preview ..."
  rustup toolchain install "$pinned" --profile minimal \
    --component rustfmt --component clippy --component llvm-tools-preview \
    || die "Could not install Rust $pinned."
  (cd "$ROOT_DIR" && rustup show active-toolchain >/dev/null)

  if ! have cargo-llvm-cov; then
    log "Installing cargo-llvm-cov ..."
    (cd "$ROOT_DIR" && cargo install cargo-llvm-cov --locked)
  else
    log "cargo-llvm-cov is already installed."
  fi
}

detect_local_ip() {
  local ip=""
  if [[ "$PLATFORM" == macos ]]; then
    for iface in en0 en1 en2; do
      ip="$(ipconfig getifaddr "$iface" 2>/dev/null || true)"
      [[ -n "$ip" ]] && break
    done
  else
    ip="$(hostname -I 2>/dev/null | awk '{print $1}' || true)"
  fi
  printf '%s' "$ip"
}

setup_project() {
  log "Preparing local project configuration ..."

  if [[ ! -f "$ROOT_DIR/.env" ]]; then
    cp "$ROOT_DIR/.env.example" "$ROOT_DIR/.env"
    log "Created .env from .env.example. Review the secrets before production use."
  else
    log ".env already exists."
  fi

  if [[ ! -f "$ROOT_DIR/certs/cert.pem" || ! -f "$ROOT_DIR/certs/key.pem" ]]; then
    log "Generating local HTTPS certificates with mkcert ..."
    mkdir -p "$ROOT_DIR/certs"
    local mkcert_args=(localhost 127.0.0.1 ::1)
    local local_ip
    local_ip="$(detect_local_ip)"
    if [[ -n "$local_ip" && "$local_ip" != "127.0.0.1" ]]; then
      mkcert_args+=("$local_ip")
    fi
    mkcert -key-file "$ROOT_DIR/certs/key.pem" -cert-file "$ROOT_DIR/certs/cert.pem" "${mkcert_args[@]}"
  else
    log "Local HTTPS certificates already exist in certs/."
  fi

  if [[ ! -f "$ROOT_DIR/frontend/certs/cert.pem" || ! -f "$ROOT_DIR/frontend/certs/key.pem" ]]; then
    mkdir -p "$ROOT_DIR/frontend/certs"
    cp "$ROOT_DIR/certs/cert.pem" "$ROOT_DIR/frontend/certs/cert.pem"
    cp "$ROOT_DIR/certs/key.pem" "$ROOT_DIR/frontend/certs/key.pem"
    log "Copied local HTTPS certificates to frontend/certs/ for host-side ng serve."
  fi

  local marker="$ROOT_DIR/frontend/node_modules/.package-lock.json"
  if [[ ! -d "$ROOT_DIR/frontend/node_modules" || ! -f "$marker" || "$ROOT_DIR/frontend/package-lock.json" -nt "$marker" ]]; then
    log "Installing frontend dependencies (npm ci) ..."
    (cd "$ROOT_DIR/frontend" && npm ci)
  else
    log "Frontend dependencies are already installed."
  fi

  log "Installing Playwright Chromium ..."
  (cd "$ROOT_DIR/frontend" && npx playwright install chromium)
  if [[ "$PLATFORM" == linux ]]; then
    log "On Linux, if Chromium lacks system libraries run: (cd frontend && npx playwright install-deps chromium)"
  fi
}

print_status() {
  local status="$1"
  local name="$2"
  local detail="${3:-}"
  printf '  [%-7s] %-20s %s\n' "$status" "$name" "$detail"
}

check_cmd_version() {
  local cmd="$1"
  shift
  if have "$cmd"; then
    local out ver
    out="$("$cmd" "$@" 2>&1 || true)"
    ver="${out%%$'\n'*}"
    print_status "OK" "$cmd" "$ver"
  else
    print_status "MISSING" "$cmd" "not found"
    MISSING=1
  fi
}

check_docker() {
  if [[ "$SKIP_DOCKER" == true ]]; then
    print_status "SKIP" "docker" "skipped (--skip-docker)"
    return 0
  fi
  setup_macos_orbstack_env
  if have docker; then
    print_status "OK" "docker" "$(docker --version 2>/dev/null | head -n1 || true)"
    if docker compose version >/dev/null 2>&1; then
      print_status "OK" "docker compose" "$(docker compose version 2>/dev/null | head -n1 || true)"
    else
      print_status "MISSING" "docker compose" "plugin not available - run ./scripts/setup-dev-tools.sh"
      MISSING=1
    fi
    if ! docker info >/dev/null 2>&1; then
      print_status "INFO" "docker daemon" "not running - start OrbStack with 'orbctl start' / the Docker service"
    fi
  else
    print_status "MISSING" "docker" "not found"
    MISSING=1
    print_status "MISSING" "docker compose" "not found"
    MISSING=1
  fi
}

playwright_cache_dir() {
  if [[ "$PLATFORM" == macos ]]; then
    printf '%s/Library/Caches/ms-playwright' "$HOME"
  else
    printf '%s/ms-playwright' "${XDG_CACHE_HOME:-$HOME/.cache}"
  fi
}

run_checks() {
  MISSING=0
  setup_macos_env
  if [[ -f "$HOME/.cargo/env" ]]; then
    # shellcheck disable=SC1090
    . "$HOME/.cargo/env"
  fi
  load_nvm
  log "Checking required tools ..."

  check_cmd_version git --version
  check_cmd_version curl --version
  check_cmd_version jq --version
  check_cmd_version openssl version
  check_cmd_version gh --version
  check_cmd_version mkcert -version

  check_docker

  local pinned toolchains rust_toolchain_installed
  pinned="$(pinned_rust_version)"
  rust_toolchain_installed=false
  if have rustup; then
    print_status "OK" "rustup" "$(rustup --version 2>/dev/null | head -n1 || true)"
    toolchains="$(rustup toolchain list 2>/dev/null || true)"
    if [[ -n "$pinned" ]] && printf '%s\n' "$toolchains" | awk -v p="$pinned" 'index($1, p) == 1 { found = 1 } END { exit !found }'; then
      rust_toolchain_installed=true
    fi
  else
    print_status "MISSING" "rustup" "not found"
    MISSING=1
  fi

  if [[ "$rust_toolchain_installed" == true ]] && have rustc; then
    local out rust_ver
    out="$(rustc --version 2>&1 || true)"
    rust_ver="${out%%$'\n'*}"
    if [[ "$rust_ver" == "rustc $pinned "* ]]; then
      print_status "OK" "rustc" "$rust_ver"
    else
      print_status "MISSING" "rustc" "$rust_ver (expected rustc $pinned)"
      MISSING=1
    fi
  else
    print_status "MISSING" "rustc" "Rust $pinned not installed"
    MISSING=1
  fi

  if [[ "$rust_toolchain_installed" == true ]] && have cargo; then
    print_status "OK" "cargo" "$(cargo --version 2>/dev/null | head -n1 || true)"
    if cargo fmt --version >/dev/null 2>&1; then
      print_status "OK" "cargo fmt" "$(cargo fmt --version 2>/dev/null | head -n1 || true)"
    else
      print_status "MISSING" "cargo fmt" "not installed"
      MISSING=1
    fi
    if cargo clippy --version >/dev/null 2>&1; then
      print_status "OK" "cargo clippy" "$(cargo clippy --version 2>/dev/null | head -n1 || true)"
    else
      print_status "MISSING" "cargo clippy" "not installed"
      MISSING=1
    fi
    if have cargo-llvm-cov && cargo llvm-cov --version >/dev/null 2>&1; then
      print_status "OK" "cargo-llvm-cov" "$(cargo llvm-cov --version 2>/dev/null | head -n1 || true)"
    else
      print_status "MISSING" "cargo-llvm-cov" "not installed"
      MISSING=1
    fi
  else
    print_status "MISSING" "cargo" "not found"
    MISSING=1
    print_status "MISSING" "cargo fmt" "not installed"
    MISSING=1
    print_status "MISSING" "cargo clippy" "not installed"
    MISSING=1
    print_status "MISSING" "cargo-llvm-cov" "not installed"
    MISSING=1
  fi

  if have node; then
    local major
    major="$(node_major)"
    if [[ "$major" == "24" ]]; then
      print_status "OK" "node" "$(node --version)"
    else
      print_status "MISSING" "node" "$(node --version) (Node.js 24 required)"
      MISSING=1
    fi
  else
    print_status "MISSING" "node" "not found"
    MISSING=1
  fi
  check_cmd_version npm --version

  if [[ "$PROJECT_SETUP" == true ]]; then
    log "Checking project setup ..."
    if [[ -f "$ROOT_DIR/.env" ]]; then
      print_status "OK" ".env" "present"
    else
      print_status "MISSING" ".env" "run the script without --no-project"
      MISSING=1
    fi
    if [[ -f "$ROOT_DIR/certs/cert.pem" && -f "$ROOT_DIR/certs/key.pem" ]]; then
      print_status "OK" "certs/" "present"
    else
      print_status "MISSING" "certs/" "cert.pem/key.pem missing"
      MISSING=1
    fi
    if [[ -d "$ROOT_DIR/frontend/node_modules" ]]; then
      print_status "OK" "node_modules" "present"
    else
      print_status "MISSING" "node_modules" "run npm ci in frontend/"
      MISSING=1
    fi
    local pw_cache
    pw_cache="$(playwright_cache_dir)"
    if [[ -d "$pw_cache" ]] && ls -d "$pw_cache"/chromium-* >/dev/null 2>&1; then
      print_status "OK" "Playwright" "Chromium installed"
    else
      print_status "MISSING" "Playwright" "run npx playwright install chromium in frontend/"
      MISSING=1
    fi
  fi

  echo
  if [[ "$MISSING" -eq 0 ]]; then
    log "All required tools are available."
    return 0
  fi
  warn "Some required tools or project files are missing. Run ./scripts/setup-dev-tools.sh to install them."
  return 1
}

while [[ $# -gt 0 ]]; do
  case "$1" in
    --check) CHECK_ONLY=true ;;
    --no-project) PROJECT_SETUP=false ;;
    --skip-docker) SKIP_DOCKER=true ;;
    -h|--help) usage; exit 0 ;;
    *)
      usage >&2
      die "Unknown option: $1"
      ;;
  esac
  shift
done

detect_platform

if [[ "$CHECK_ONLY" == true ]]; then
  run_checks
  exit $?
fi

if [[ "$PLATFORM" == macos ]]; then
  ensure_brew
fi

log "Installing base tools ..."
ensure_tool git git git git git
ensure_tool curl curl curl curl curl
ensure_tool jq jq jq jq jq
ensure_openssl
ensure_gh
ensure_mkcert
ensure_docker
ensure_node
ensure_rust

if [[ "$PROJECT_SETUP" == true ]]; then
  setup_project
fi

echo
log "Setup finished."
run_checks
