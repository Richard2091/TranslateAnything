// 下载安装包。做法与软件内的更新通道一致（src-tauri/src/update.rs）：
// 各加速镜像同时开始下载，测速几秒后留下最快的继续、其余断开；下完按 SHA-256 校验。
// 镜像是第三方服务，校验不过的文件不会交给用户；镜像全部失败或没有校验值时，改从 GitHub 官方地址下载。
//
// 与软件内的差别：GitHub 官方下载地址不允许网页跨域读取数据，浏览器里测不了它的速度，
// 所以官方地址不参与测速，只作兜底和手动入口。

/** 测速时长：从连上算起，这么久内按总耗时折算速度 */
const PROBE_MS = 3000;
/** 连接超时 */
const CONNECT_MS = 10000;
/** 第一个通道测完后，再等其他通道这么久 */
const GRACE_MS = 1500;
/** 下载中这么久没收到数据就放弃这个通道 */
const STALL_MS = 20000;
/** 安装包大小上限，防止下载到意外的大文件 */
const MAX_ASSET = 200 * 1024 * 1024;

/** 安装包的 GitHub 官方下载地址（走镜像时在前面加镜像前缀） */
export const githubUrl = (release, name) =>
  `https://github.com/${release.repo}/releases/download/${release.tag}/${encodeURIComponent(name)}`;

/** 通道显示名：镜像域名 */
const viaOf = (prefix) => {
  try {
    return new URL(prefix).host;
  } catch {
    return prefix;
  }
};

/** 等一个结果，超时返回 null */
function withTimeout(promise, ms) {
  let timer;
  const timeout = new Promise((resolve) => (timer = setTimeout(() => resolve(null), ms)));
  return Promise.race([promise, timeout]).finally(() => clearTimeout(timer));
}

/** 读下一块数据。通道被断开时这个读取会失败，先接住，免得报"未处理的错误" */
function nextChunk(p) {
  if (!p.pending) {
    p.pending = p.reader.read();
    p.pending.catch(() => {});
  }
  return p.pending;
}

function take(p, chunk) {
  p.pending = null;
  if (chunk.done) {
    p.done = true;
    return;
  }
  p.chunks.push(chunk.value);
  p.received += chunk.value.byteLength;
  if (p.received > MAX_ASSET) throw new Error("文件过大");
}

/** 连上一个通道并读 PROBE_MS 这么久，算出速度 */
async function probe(p, url, size) {
  const start = performance.now();
  const connect = setTimeout(() => p.ctl.abort(), CONNECT_MS);
  let resp;
  try {
    resp = await fetch(p.prefix + url, { signal: p.ctl.signal, cache: "no-store", credentials: "omit", referrerPolicy: "no-referrer" });
  } finally {
    clearTimeout(connect);
  }
  if (!resp.ok || !resp.body) throw new Error(`HTTP ${resp.status}`);
  // 镜像出错时可能返回 200 的网页：长度对不上就不用它
  const len = Number(resp.headers.get("content-length") || 0);
  if (len && !resp.headers.get("content-encoding") && (len > MAX_ASSET || (size && len !== size))) throw new Error("长度不符");
  p.reader = resp.body.getReader();
  const until = performance.now() + PROBE_MS;
  while (!p.done) {
    const left = until - performance.now();
    if (left <= 0) break;
    const chunk = await withTimeout(nextChunk(p), left);
    if (!chunk) break;
    take(p, chunk);
  }
  p.speed = (p.received / Math.max(1, performance.now() - start)) * 1000;
  console.info(`下载测速：${viaOf(p.prefix)} ${Math.round(p.speed / 1024)} KB/s`);
}

/** 各通道同时测速，留下最快的（已经下完的优先），其余断开；都连不上时返回 undefined */
async function openFastest(prefixes, url, size, signal) {
  const probes = prefixes.map((prefix) => ({ prefix, ctl: new AbortController(), reader: null, pending: null, chunks: [], received: 0, done: false, speed: 0, ok: false, dropped: false }));
  const stopAll = () => probes.forEach((p) => p.ctl.abort());
  signal.addEventListener("abort", stopAll);
  let grace;
  await new Promise((resolve) => {
    let left = probes.length;
    for (const p of probes) {
      probe(p, url, size)
        .then(() => (p.ok = true), (e) => p.dropped || console.info(`下载通道 ${viaOf(p.prefix)} 不可用：${e.message}`))
        .finally(() => {
          left--;
          if (left === 0 || (p.ok && p.done)) resolve();
          else if (p.ok) grace ??= setTimeout(resolve, GRACE_MS);
        });
    }
  });
  clearTimeout(grace);
  signal.removeEventListener("abort", stopAll);
  const best = probes.filter((p) => p.ok).sort((a, b) => b.done - a.done || b.speed - a.speed)[0];
  for (const p of probes) {
    if (p === best) continue;
    p.dropped = true;
    p.ctl.abort();
  }
  return signal.aborted ? (best?.ctl.abort(), undefined) : best;
}

/** 把选中的通道读完 */
async function finish(p, size, signal, onProgress) {
  const stop = () => p.ctl.abort();
  signal.addEventListener("abort", stop);
  try {
    onProgress(p.received);
    while (!p.done) {
      const chunk = await withTimeout(nextChunk(p), STALL_MS);
      if (!chunk) throw new Error("长时间没有数据");
      take(p, chunk);
      onProgress(p.received);
    }
    if (size && p.received !== size) throw new Error("文件不完整");
    return new Blob(p.chunks, { type: "application/octet-stream" });
  } finally {
    signal.removeEventListener("abort", stop);
  }
}

async function sha256(blob) {
  const digest = await crypto.subtle.digest("SHA-256", await blob.arrayBuffer());
  return [...new Uint8Array(digest)].map((b) => b.toString(16).padStart(2, "0")).join("");
}

function save(blob, name) {
  const a = document.createElement("a");
  a.href = URL.createObjectURL(blob);
  a.download = name;
  document.body.append(a);
  a.click();
  a.remove();
  setTimeout(() => URL.revokeObjectURL(a.href), 60000);
}

/**
 * 下载一个安装包。onState 收到进度：
 * { phase: "probing" } / { phase: "downloading", via, percent } / { phase: "verifying", via } /
 * { phase: "done", via } / { phase: "fallback" }。signal 中止时直接返回，不再回调。
 */
export async function download(release, asset, { signal, onState }) {
  const url = githubUrl(release, asset.name);
  // 没有校验值、或浏览器不支持校验（非 HTTPS 页面、旧浏览器）时不经第三方镜像
  const canVerify = !!asset.sha256 && !!globalThis.crypto?.subtle && typeof ReadableStream !== "undefined";
  let prefixes = canVerify ? [...(release.mirrors ?? [])] : [];
  while (prefixes.length && !signal.aborted) {
    onState({ phase: "probing" });
    const best = await openFastest(prefixes, url, asset.size, signal);
    if (!best) break;
    const via = viaOf(best.prefix);
    try {
      const blob = await finish(best, asset.size, signal, (n) => onState({ phase: "downloading", via, percent: asset.size ? Math.min(100, Math.floor((n * 100) / asset.size)) : 0 }));
      onState({ phase: "verifying", via });
      if ((await sha256(blob)) !== asset.sha256) throw new Error("校验值不符");
      if (signal.aborted) return;
      save(blob, asset.name);
      onState({ phase: "done", via });
      return;
    } catch (e) {
      best.ctl.abort();
      if (signal.aborted) return;
      // 这个通道不行：去掉它，剩下的重新测速
      console.warn(`下载通道 ${via} 失败：${e.message}`);
      prefixes = prefixes.filter((x) => x !== best.prefix);
    }
  }
  if (signal.aborted) return;
  onState({ phase: "fallback" });
  location.assign(url);
}
