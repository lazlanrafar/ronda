#!/bin/sh
# Ronda agent installer. Run it again to update; it keeps the saved hub and token.
#   curl -fsSL https://HUB/install.sh | sudo sh -s -- --hub https://HUB --token rnd_...
#   ... | sudo sh -s -- --uninstall
set -eu
umask 077

BIN=/usr/local/bin/ronda-agent
CONF=/etc/ronda/agent.env
UNIT=/etc/systemd/system/ronda-agent.service

die() { echo "ronda: $*" >&2; exit 1; }

main() {
  hub='' token='' uninstall='' allow_http=''
  while [ $# -gt 0 ]; do
    case "$1" in
      --hub) [ $# -ge 2 ] || die "--hub needs a value"; hub=${2%/}; shift 2 ;;
      --token) [ $# -ge 2 ] || die "--token needs a value"; token=$2; shift 2 ;;
      --allow-http) allow_http=1; shift ;;
      --uninstall) uninstall=1; shift ;;
      *) die "unknown option $1" ;;
    esac
  done

  [ "$(id -u)" = 0 ] || die "run this as root (use sudo)"
  command -v systemctl >/dev/null || die "systemd is required"

  if [ -n "$uninstall" ]; then
    systemctl disable --now ronda-agent 2>/dev/null || true
    rm -f "$UNIT" "$BIN" "$CONF"
    rmdir /etc/ronda 2>/dev/null || true
    systemctl daemon-reload
    echo "ronda: agent removed. Delete the server in the hub as well."
    return
  fi

  if [ -f "$CONF" ]; then
    [ -n "$hub" ] || hub=$(sed -n 's/^RONDA_HUB=//p' "$CONF")
    [ -n "$token" ] || token=$(sed -n 's/^RONDA_TOKEN=//p' "$CONF")
    [ -n "$allow_http" ] || allow_http=$(sed -n 's/^RONDA_ALLOW_HTTP=//p' "$CONF")
  fi
  if [ -z "$hub" ] || [ -z "$token" ]; then die "--hub and --token are required"; fi
  case "$token" in *[!A-Za-z0-9_-]*) die "the token has unexpected characters" ;; esac
  case "$hub" in
    *[!A-Za-z0-9:/._-]*) die "the hub address has unexpected characters" ;;
    https://*) ;;
    http://*) [ "$allow_http" = 1 ] || die "the hub must use https (or pass --allow-http for a trusted network)" ;;
    *) die "the hub must start with https://" ;;
  esac

  case "$(uname -m)" in
    x86_64) arch=amd64 ;;
    aarch64) arch=arm64 ;;
    *) die "$(uname -m) is not supported, only amd64 and arm64" ;;
  esac

  tmp=$(mktemp -d)
  trap 'rm -rf "$tmp"' EXIT
  file=ronda-agent-linux-$arch
  curl -fsSL "$hub/download/$file" -o "$tmp/agent" || die "could not download the agent from $hub"
  want=$(curl -fsSL "$hub/download/$file.sha256" | cut -d' ' -f1) || die "could not download the checksum"
  got=$(sha256sum "$tmp/agent" | cut -d' ' -f1)
  if [ -z "$want" ] || [ "$want" != "$got" ]; then die "the download does not match its checksum"; fi
  chmod 755 "$tmp/agent"
  "$tmp/agent" --version >/dev/null || die "the agent does not run on this machine"

  mkdir -p /etc/ronda
  { echo "RONDA_HUB=$hub"; echo "RONDA_TOKEN=$token"
    [ -z "$allow_http" ] || echo "RONDA_ALLOW_HTTP=1"
    [ ! -f "$CONF" ] || grep -E '^RONDA_(INTERVAL|DISK_SCAN_HOURS)=' "$CONF" || true
  } > "$tmp/env"
  install -m 600 "$tmp/env" "$CONF"
  install -m 755 "$tmp/agent" "$BIN"

  # Root is needed for Docker and to size every folder; the sandbox takes away writing.
  cat > "$UNIT" <<'U'
[Unit]
Description=Ronda monitoring agent
After=network-online.target
Wants=network-online.target

[Service]
EnvironmentFile=/etc/ronda/agent.env
ExecStart=/usr/local/bin/ronda-agent
Restart=always
RestartSec=10
MemoryMax=64M
CPUQuota=20%
Nice=10
NoNewPrivileges=yes
ProtectSystem=strict
ProtectHome=read-only
PrivateTmp=no
ProtectKernelTunables=yes
ProtectKernelModules=yes
ProtectControlGroups=yes
RestrictNamespaces=yes
RestrictSUIDSGID=yes
LockPersonality=yes
MemoryDenyWriteExecute=yes
CapabilityBoundingSet=CAP_DAC_READ_SEARCH CAP_SYS_PTRACE
RestrictAddressFamilies=AF_INET AF_INET6 AF_UNIX

[Install]
WantedBy=multi-user.target
U
  chmod 644 "$UNIT"
  systemctl daemon-reload
  systemctl enable -q ronda-agent
  systemctl restart ronda-agent
  sleep 2
  systemctl is-active -q ronda-agent || die "the agent did not start, see: journalctl -u ronda-agent"
  echo "ronda: agent installed. It reports to $hub"
}

main "$@"
