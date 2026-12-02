#!/usr/bin/env bash
# 按 CHANGELOG 刷新一个 Release 的更新说明：发布页正文，以及更新清单 latest.json 里的 changelog（改了就重新签名）。
# 内容没变的不动；还没生成清单的（发布流程打包中）只改正文，清单由发布流程最后一步带上说明生成。
#
# 用法：bash scripts/sync-release-notes.sh <标签>
# 环境变量：GH_TOKEN、GITHUB_REPOSITORY，清单有变化时还要 UPDATE_SIGNING_KEY
set -euo pipefail

tag="$1"
ver="${tag#v}"
dir=$(cd "$(dirname "$0")" && pwd)
repo=(--repo "$GITHUB_REPOSITORY")
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

# 发布页正文（比较时忽略末尾空行和换行符差异）
node "$dir/changelog.mjs" body "$ver" > "$work/body.md"
gh release view "$tag" "${repo[@]}" --json body -q .body > "$work/old.md"
if [ "$(tr -d '\r' < "$work/old.md")" != "$(cat "$work/body.md")" ]; then
  gh release edit "$tag" "${repo[@]}" --notes-file "$work/body.md" > /dev/null
  echo "$tag：已更新发布页正文"
fi

# 更新清单
if gh release view "$tag" "${repo[@]}" --json assets -q '.assets[].name' | grep -qx latest.json; then
  gh release download "$tag" "${repo[@]}" --pattern latest.json --dir "$work"
  jq -S . "$work/latest.json" > "$work/old.json"
  node "$dir/changelog.mjs" manifest "$ver" "$work/latest.json"
  jq -S . "$work/latest.json" > "$work/new.json"
  if ! cmp -s "$work/new.json" "$work/old.json"; then
    bash "$dir/sign-manifest.sh" "$work/latest.json"
    gh release upload "$tag" "$work/latest.json" "$work/latest.json.sig" "${repo[@]}" --clobber
    echo "$tag：已更新 latest.json 里的更新说明并重新签名"
  fi
fi
