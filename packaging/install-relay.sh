#!/bin/sh
# One-command relay installer for a VPS or a computer with a public IP.
# Example:
# curl -fsSL https://raw.githubusercontent.com/farrashaykar/AnywhereMCP/main/packaging/install-relay.sh | sudo sh -s -- --host mcp.example.org --email you@example.org
# Remove the service: sudo sh install-relay.sh --remove
set -eu

repo="farrashaykar/AnywhereMCP"
service="anywheremcp-tunnel"
unit="/etc/systemd/system/${service}.service"
runtime="/run/${service}"
log="${runtime}/relay.log"
tmpfiles="/etc/tmpfiles.d/${service}.conf"
bin="/usr/local/bin/anywheremcp"
home="/var/lib/anywheremcp-tunnel"
host=""
email=""
binary=""
cert=""
key=""
bind="0.0.0.0:443"
mode="install"

usage() {
  cat <<'EOF'
Usage: install-relay.sh --host mcp.example.org [--email you@example.org]
       install-relay.sh --host mcp.example.org --cert CERT --key KEY
       install-relay.sh --remove

Options:
  --host NAME      Public DNS hostname pointed at this server (required)
  --email ADDRESS  Email for Let's Encrypt registration
  --cert PATH      Existing PEM certificate chain (use with --key)
  --key PATH       Existing PEM private key (use with --cert)
  --binary PATH    Install this local anywheremcp binary instead of downloading
  --bind ADDRESS   Listen address, default 0.0.0.0:443
  --home PATH      Private relay state, default /var/lib/anywheremcp-tunnel
  --remove         Stop and remove the systemd unit and renewal hook
  --help           Show this help
EOF
}

need_value() {
  if [ "$#" -lt 2 ]; then
    echo "Missing value for $1" >&2
    exit 1
  fi
}

supports_tunnel() {
  [ -x "$1" ] && "$1" tunnel serve --help >/dev/null 2>&1
}

checksum() {
  if command -v sha256sum >/dev/null 2>&1; then
    sha256sum -c -
  else
    shasum -a 256 -c -
  fi
}

while [ "$#" -gt 0 ]; do
  case "$1" in
    --host) need_value "$@"; host="$2"; shift 2 ;;
    --email) need_value "$@"; email="$2"; shift 2 ;;
    --binary) need_value "$@"; binary="$2"; shift 2 ;;
    --cert) need_value "$@"; cert="$2"; shift 2 ;;
    --key) need_value "$@"; key="$2"; shift 2 ;;
    --bind) need_value "$@"; bind="$2"; shift 2 ;;
    --home) need_value "$@"; home="$2"; shift 2 ;;
    --remove|--uninstall) mode="remove"; shift ;;
    --help|-h) usage; exit 0 ;;
    *) echo "Unknown option: $1" >&2; usage >&2; exit 1 ;;
  esac
done

if [ "$(id -u)" -ne 0 ]; then
  echo "Run this installer as root (for example with sudo)." >&2
  exit 1
fi

if [ "$mode" = "remove" ]; then
  if command -v systemctl >/dev/null 2>&1; then
    systemctl disable --now "${service}.service" >/dev/null 2>&1 || true
  fi
  rm -f "$unit" /etc/letsencrypt/renewal-hooks/deploy/anywheremcp-tunnel.sh "$tmpfiles" "$log" 2>/dev/null || true
  rmdir "$runtime" 2>/dev/null || true
  if command -v systemctl >/dev/null 2>&1; then
    systemctl daemon-reload
  fi
  echo "Relay service removed. Certificates, state in $home and the binary were kept."
  exit 0
fi

if ! command -v systemctl >/dev/null 2>&1; then
  echo "systemd is required. Use a systemd-based Linux server, or run anywheremcp tunnel serve under your own service manager." >&2
  exit 1
fi
if [ -z "$host" ]; then
  echo "--host is required, for example --host mcp.example.org" >&2
  exit 1
fi
host=$(printf '%s' "$host" | tr 'A-Z' 'a-z')
case "$host" in
  *.*) ;;
  *) echo "Use a public DNS hostname such as mcp.example.org" >&2; exit 1 ;;
esac
case "$host" in
  *[!a-z0-9.-]*|.*|*.|*..*|*.-*|*-.*) echo "Invalid public hostname: $host" >&2; exit 1 ;;
esac

if [ -n "$cert" ] || [ -n "$key" ]; then
  if [ -z "$cert" ] || [ -z "$key" ]; then
    echo "Pass both --cert and --key together." >&2
    exit 1
  fi
fi

if [ -n "$binary" ]; then
  [ -f "$binary" ] || { echo "Binary not found: $binary" >&2; exit 1; }
  if ! supports_tunnel "$binary"; then
    echo "That binary does not include tunnel serve. Build main or use AnywhereMCP v2.1.0 or newer." >&2
    exit 1
  fi
  install -d -m 0755 "$(dirname "$bin")"
  install -m 0755 "$binary" "$bin"
else
  existing=$(command -v anywheremcp 2>/dev/null || true)
  if [ -n "$existing" ] && supports_tunnel "$existing"; then
    bin="$existing"
  else
    version="${AMCP_VERSION:-}"
    if [ -z "$version" ]; then
      version=$(curl -fsSI "https://github.com/$repo/releases/latest" 2>/dev/null |
        tr -d '\r' |
        sed -n 's/^[Ll]ocation:[[:space:]]*.*\/releases\/tag\/v\([^[:space:]]*\)$/\1/p' |
        head -n 1 || true)
    fi
    if [ -z "$version" ]; then
      version=$(curl -fsSL "https://api.github.com/repos/$repo/releases/latest" |
        sed -n 's/.*"tag_name"[[:space:]]*:[[:space:]]*"v\([^"]*\)".*/\1/p')
    fi
    [ -n "$version" ] || { echo "Cannot resolve the latest release. Pass --binary with a v2.1.0+ build." >&2; exit 1; }
    case "$version" in ''|*[!a-zA-Z0-9.-]*|.|..) echo "Invalid release version: $version" >&2; exit 1 ;; esac
    os=$(uname -s)
    arch=$(uname -m)
    case "$os/$arch" in
      Linux/x86_64) kind=bundle; asset="AnywhereMCP-$version-linux-x86_64.tar.gz" ;;
      Linux/aarch64) kind=raw; asset="AnywhereMCP-$version-linux-aarch64" ;;
      *) echo "No packaged Linux binary for $os/$arch. Pass --binary with a v2.1.0+ build." >&2; exit 1 ;;
    esac
    base="${AMCP_RELEASE_BASE:-https://github.com/$repo/releases/download/v$version}"
    tmp=$(mktemp -d)
    trap 'rm -rf "$tmp"' EXIT
    echo "Downloading AnywhereMCP $version..."
    curl -fsSL "$base/$asset" -o "$tmp/$asset"
    curl -fsSL "$base/AnywhereMCP-$version-SHA256SUMS.txt" -o "$tmp/SHA256SUMS.txt"
    sum_line=""
    while IFS= read -r line || [ -n "$line" ]; do
      line=$(printf '%s' "$line" | tr -d '\r')
      case "$line" in
        *"  $asset")
          hash=${line%"  $asset"}
          case "$hash" in
            *[!0-9a-fA-F]*) ;;
            *)
              if [ "${#hash}" -eq 64 ]; then
                if [ -n "$sum_line" ]; then
                  echo "Checksum verification failed." >&2
                  exit 1
                fi
                sum_line="$line"
              fi
              ;;
          esac
          ;;
      esac
    done < "$tmp/SHA256SUMS.txt"
    [ -n "$sum_line" ] || { echo "Checksum verification failed." >&2; exit 1; }
    (cd "$tmp" && printf '%s\n' "$sum_line" | checksum) || { echo "Checksum verification failed." >&2; exit 1; }
    if [ "$kind" = bundle ]; then
      tar -xzf "$tmp/$asset" -C "$tmp"
      candidate="$tmp/AnywhereMCP-$version-linux-x86_64/anywheremcp"
    else
      candidate="$tmp/$asset"
      chmod +x "$candidate"
    fi
    if ! supports_tunnel "$candidate"; then
      echo "Release $version does not include tunnel serve. Install release v2.1.0 or newer, or pass --binary from main." >&2
      exit 1
    fi
    install -d -m 0755 "$(dirname "$bin")"
    install -m 0755 "$candidate" "$bin"
    echo "Installed $bin (version $version)."
  fi
fi

if ! supports_tunnel "$bin"; then
  echo "$bin does not include tunnel serve. Install AnywhereMCP v2.1.0 or newer." >&2
  exit 1
fi

if command -v ufw >/dev/null 2>&1 && ufw status 2>/dev/null | grep -q "Status: active"; then
  ufw allow 80/tcp </dev/null >/dev/null || true
  ufw allow 443/tcp </dev/null >/dev/null || true
  echo "Opened TCP 80 and 443 in ufw."
fi

if command -v getent >/dev/null 2>&1; then
  resolved=$(getent ahosts "$host" 2>/dev/null | awk '{print $1}' | sort -u | head -n 3 | tr '\n' ' ' || true)
  if [ -n "$resolved" ]; then
    echo "Resolved $host to: $resolved"
  else
    echo "Warning: $host did not resolve yet. Point DNS to this server before pairing." >&2
  fi
fi

custom_cert=""
if [ -z "$cert" ]; then
  if [ -z "$email" ]; then
    echo "--email is required for a Let's Encrypt certificate, or pass --cert and --key." >&2
    exit 1
  fi
  if ! command -v certbot >/dev/null 2>&1; then
    if command -v apt-get >/dev/null 2>&1; then
      echo "Installing certbot..."
      DEBIAN_FRONTEND=noninteractive apt-get update -qq </dev/null
      DEBIAN_FRONTEND=noninteractive apt-get install -y -qq certbot </dev/null
    else
      echo "Install certbot first, or pass --cert and --key." >&2
      exit 1
    fi
  fi
  cert="/etc/letsencrypt/live/$host/fullchain.pem"
  key="/etc/letsencrypt/live/$host/privkey.pem"
  if [ ! -f "$cert" ] || [ ! -f "$key" ]; then
    echo "Requesting a Let's Encrypt certificate for $host..."
    certbot certonly --standalone --non-interactive --agree-tos --email "$email" -d "$host" </dev/null
  fi
else
  custom_cert=1
fi
for path in "$cert" "$key"; do
  if [ ! -r "$path" ]; then
    echo "Cannot read $path" >&2
    exit 1
  fi
done

install -d -m 0700 "$home"
cat > "$unit" <<EOF
[Unit]
Description=AnywhereMCP tunnel relay
After=network-online.target
Wants=network-online.target

[Service]
Type=simple
ExecStart=${bin} --home ${home} tunnel serve --host ${host} --bind ${bind} --cert ${cert} --key ${key}
Restart=on-failure
RestartSec=3
NoNewPrivileges=true
PrivateTmp=true
ProtectHome=true
ProtectSystem=full
ProtectKernelTunables=true
ProtectControlGroups=true
RestrictSUIDSGID=true
StandardOutput=append:${log}
StandardError=append:${log}

[Install]
WantedBy=multi-user.target
EOF

if [ -z "$custom_cert" ] && [ -d /etc/letsencrypt ]; then
  mkdir -p /etc/letsencrypt/renewal-hooks/deploy
  cat > /etc/letsencrypt/renewal-hooks/deploy/anywheremcp-tunnel.sh <<EOF
#!/bin/sh
systemctl restart ${service}.service
EOF
  chmod 0755 /etc/letsencrypt/renewal-hooks/deploy/anywheremcp-tunnel.sh
fi

install -d -m 0700 "$runtime"
printf 'd %s 0700 root root -\n' "$runtime" > "$tmpfiles"
if command -v systemd-tmpfiles >/dev/null 2>&1; then
  systemd-tmpfiles --create "$tmpfiles" >/dev/null 2>&1 || true
fi
systemctl daemon-reload
systemctl enable "${service}.service" >/dev/null
rm -f "$log" 2>/dev/null || true
systemctl restart "${service}.service"

state=""
i=0
while [ "$i" -lt 30 ]; do
  state=$(systemctl show -p ActiveState --value "${service}.service" 2>/dev/null || true)
  if [ "$state" = "active" ] || [ "$state" = "failed" ]; then
    break
  fi
  sleep 0.5
  i=$((i + 1))
done
if [ "$state" != "active" ]; then
  echo "Relay failed to start. Check: systemctl status ${service}" >&2
  if [ -f "$log" ]; then
    tail -n 20 "$log" >&2 || true
  fi
  exit 1
fi

invite=""
i=0
while [ "$i" -lt 30 ]; do
  if [ -f "$log" ]; then
    invite=$(sed -n 's/^Pairing invite (one-time): //p' "$log" | tail -n 1)
  fi
  [ -n "$invite" ] && break
  sleep 0.5
  i=$((i + 1))
done
if [ -n "$invite" ]; then
  : > "$log"
fi

echo
echo "AnywhereMCP tunnel relay is running."
echo "Public MCP endpoint: https://${host}/mcp"
if [ -n "$invite" ]; then
  echo "Pairing invite (one-time): ${invite}"
  echo "Paste it in AnywhereMCP desktop -> Connections -> Connect AI web."
  echo "Keep it private. It is consumed by the first gateway that connects."
else
  echo "Pairing invite was not captured. Restart the service to print a fresh invite in ${log}:"
  echo "  systemctl restart ${service}"
fi
echo "Service status: systemctl status ${service}"
