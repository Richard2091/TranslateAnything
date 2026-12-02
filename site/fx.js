// 装饰性动效：引擎名滚动条、滚动显现、卡片上跟着鼠标走的光斑。
// 独立于 main.js：这里出了问题不影响下载；系统设置了"减少动态效果"时什么都不做。

(() => {
  if (matchMedia("(prefers-reduced-motion: reduce)").matches) return;

  // 滚动条：每行内容复制一份接在后面，平移半程正好首尾相接
  for (const track of document.querySelectorAll(".marquee .track")) {
    track.append(track.firstElementChild.cloneNode(true));
    track.classList.add("run");
  }

  // 滚动显现：进入视口时加 in。加了 fx 之后未显现的元素才会先藏起来，
  // 所以脚本没跑起来时内容照常可见
  if ("IntersectionObserver" in window) {
    const seen = new IntersectionObserver(
      (entries) => {
        for (const e of entries) {
          if (!e.isIntersecting) continue;
          e.target.classList.add("in");
          seen.unobserve(e.target);
        }
      },
      { rootMargin: "0px 0px -6% 0px", threshold: 0.08 },
    );
    document.documentElement.classList.add("fx");
    for (const el of document.querySelectorAll(".reveal")) seen.observe(el);
  }

  // 卡片光斑：把鼠标在卡片里的位置写成 --mx / --my
  addEventListener(
    "pointermove",
    (e) => {
      const card = e.target instanceof Element ? e.target.closest(".card") : null;
      if (!card) return;
      const box = card.getBoundingClientRect();
      card.style.setProperty("--mx", `${e.clientX - box.left}px`);
      card.style.setProperty("--my", `${e.clientY - box.top}px`);
    },
    { passive: true },
  );
})();
