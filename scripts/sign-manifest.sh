#!/usr/bin/env bash
# 给更新清单签名：对清单原始字节做 Ed25519 签名，以十六进制写到 <清单>.sig，并用公钥自检一遍。
# 程序按 src-tauri/src/update.rs 里的 UPDATE_PUBKEYS 校验，镜像转发的清单验不过就不用。
#
# 用法：UPDATE_SIGNING_KEY=<PEM 格式的 Ed25519 私钥> bash scripts/sign-manifest.sh <latest.json>
# 发布（release.yml）和同步更新说明（notes.yml）都用它；私钥缺失或与程序内置公钥不符时报错退出。
set -euo pipefail

manifest="$1"
root=$(cd "$(dirname "$0")/.." && pwd)
if [ -z "${UPDATE_SIGNING_KEY:-}" ]; then
  echo "::error::缺少 Secrets UPDATE_SIGNING_KEY，无法签名更新清单"
  exit 1
fi

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
key="$work/key.pem"
(umask 077 && printf '%s\n' "$UPDATE_SIGNING_KEY" > "$key")

# 私钥对应的公钥必须是程序内置的公钥之一，否则签了也验不过
pub=$(openssl pkey -in "$key" -pubout -outform DER | tail -c 32 | od -An -tx1 | tr -d ' \n')
if ! grep -q "\"$pub\"" "$root/src-tauri/src/update.rs"; then
  echo "::error::签名私钥与 update.rs 里的 UPDATE_PUBKEYS 不匹配（公钥 $pub）"
  exit 1
fi

openssl pkeyutl -sign -inkey "$key" -rawin -in "$manifest" -out "$work/sig.bin"
openssl pkey -in "$key" -pubout -out "$work/pub.pem"
openssl pkeyutl -verify -pubin -inkey "$work/pub.pem" -rawin -in "$manifest" -sigfile "$work/sig.bin"
od -An -tx1 "$work/sig.bin" | tr -d ' \n' > "$manifest.sig"
