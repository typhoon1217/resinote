#!/bin/bash
# Makes the key that signs the Android app, and shows what to enter in GitHub or GitLab.
# Keep the key and its password: an app signed with another key cannot update the installed one.
#   tools/android-key.sh [folder]      (default: ~/.config/resinote-signing)
set -euo pipefail
dir=${1:-$HOME/.config/resinote-signing}
key=$dir/resinote.p12
if [[ -e $key ]]; then
  echo "$key exists already; not touching it." >&2
  exit 1
fi
umask 077
mkdir -p "$dir"
password=$(openssl rand -hex 24)
openssl req -x509 -newkey rsa:4096 -sha256 -days 10950 -nodes -subj "/CN=resinote" \
  -keyout "$dir/key.pem" -out "$dir/cert.pem" 2>/dev/null
openssl pkcs12 -export -name resinote -inkey "$dir/key.pem" -in "$dir/cert.pem" -out "$key" -passout "pass:$password"
rm "$dir/key.pem" "$dir/cert.pem"
printf '%s\n' "$password" > "$dir/password"
base64 -w0 "$key" > "$dir/keystore.base64"
cat <<TEXT
The key is in $dir. Make a backup of that folder.

In GitHub, Settings > Secrets and variables > Actions, add these as repository secrets
(in GitLab, Settings > CI/CD > Variables, as masked and protected):
  ANDROID_KEYSTORE_BASE64     the contents of $dir/keystore.base64
  ANDROID_KEYSTORE_PASSWORD   the contents of $dir/password
  ANDROID_KEY_ALIAS           resinote   (not masked: too short)
In GitLab also protect the tags v* in Settings > Repository > Protected tags.
TEXT
