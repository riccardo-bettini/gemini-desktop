(function () {
  const { invoke } = window.__TAURI__.core;
  const { listen } = window.__TAURI__.event;

  const root = document.getElementById("notifications-root");
  const MAX_VISIBLE = 3;

  let systemTheme = "dark";
  let currentSettings = null;
  let items = [];
  const dismissTimers = new Map();
  const seenIds = new Set();
  let lastReportedKey = "";

  function resolveTheme(s) {
    if (!s) return systemTheme;
    if (s.backdrop_mode === "gradient" && s.gradient) {
      return s.gradient.tone === "light" ? "light" : "dark";
    }
    if (s.theme_mode === "light" || s.theme_mode === "dark") return s.theme_mode;
    return systemTheme === "light" ? "light" : "dark";
  }

  function applyTheme() {
    root.setAttribute("data-theme", resolveTheme(currentSettings));
  }

  function kindIconSvg(item) {
    if (item.kind === "download") {
      const state = item.meta?.state;
      if (state === "completed") {
        return `<svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.1" stroke-linecap="round" stroke-linejoin="round"><polyline points="20 6 9 17 4 12"/></svg>`;
      }
      return `<svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M12 3v12"/><path d="m7 10 5 5 5-5"/><path d="M5 19h14"/></svg>`;
    }
    if (item.kind === "permission") {
      const perm = item.meta?.permission;
      if (perm === "microphone") {
        return `<svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><path d="M12 1a3 3 0 0 0-3 3v8a3 3 0 0 0 6 0V4a3 3 0 0 0-3-3z"/><path d="M19 10v2a7 7 0 0 1-14 0v-2"/><line x1="12" y1="19" x2="12" y2="23"/><line x1="8" y1="23" x2="16" y2="23"/></svg>`;
      }
      if (perm === "camera") {
        return `<svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><path d="M23 7l-7 5 7 5V7z"/><rect x="1" y="5" width="15" height="14" rx="2" ry="2"/></svg>`;
      }
      if (perm === "screen") {
        return `<svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><rect x="2" y="3" width="20" height="14" rx="2"/><line x1="8" y1="21" x2="16" y2="21"/><line x1="12" y1="17" x2="12" y2="21"/></svg>`;
      }
      if (perm === "clipboard") {
        return `<svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><path d="M16 4h2a2 2 0 0 1 2 2v14a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2h2"/><rect x="8" y="2" width="8" height="4" rx="1"/></svg>`;
      }
      return `<svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><path d="M18 8a6 6 0 0 0-12 0c0 7-3 9-3 9h18s-3-2-3-9"/><path d="M13.73 21a2 2 0 0 1-3.46 0"/></svg>`;
    }
    if (item.kind === "update") {
      return `<svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><polyline points="23 4 23 10 17 10"/><path d="M20.49 15a9 9 0 1 1-2.12-9.36L23 10"/></svg>`;
    }
    return `<svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="10"/><line x1="12" y1="16" x2="12" y2="12"/><line x1="12" y1="8" x2="12.01" y2="8"/></svg>`;
  }

  function clearTimer(id) {
    const t = dismissTimers.get(id);
    if (t) {
      clearTimeout(t);
      dismissTimers.delete(id);
    }
  }

  function scheduleAutoDismiss(item) {
    clearTimer(item.id);
    if (item.sticky || !item.auto_dismiss_ms) return;
    const t = setTimeout(() => {
      dismissTimers.delete(item.id);
      invoke("dismiss_notification", { id: item.id }).catch(() => {});
    }, item.auto_dismiss_ms);
    dismissTimers.set(item.id, t);
  }

  function handleAction(item, actionId) {
    if (item.meta?.isTest) {
      clearTimer(item.id);
      invoke("dismiss_notification", { id: item.id }).catch(() => {});
      return;
    }
    if (item.kind === "permission") {
      const requestId = item.meta?.requestId;
      if (requestId) {
        invoke("resolve_permission_prompt", { requestId, decision: actionId }).catch(() => {});
      }
      return;
    }
    if (item.kind === "download") {
      if (actionId === "cancel_download") {
        invoke("cancel_download", { id: item.meta?.downloadId || "" }).catch(() => {});
      } else if (actionId === "open_file") {
        invoke("open_download_file", { path: item.meta?.path || "" }).catch(() => {});
        invoke("dismiss_notification", { id: item.id }).catch(() => {});
      } else if (actionId === "show_folder") {
        invoke("show_download_in_folder", { path: item.meta?.path || "" }).catch(() => {});
        invoke("dismiss_notification", { id: item.id }).catch(() => {});
      }
      return;
    }
    if (item.kind === "update") {
      if (actionId === "install_update") {
        invoke("install_update").catch(() => {});
      } else {
        clearTimer(item.id);
        invoke("dismiss_notification", { id: item.id }).catch(() => {});
      }
    }
  }

  let layoutTimer = null;
  function measureCardRects() {
    const cards = root.querySelectorAll(".toast-card");
    const rects = [];
    cards.forEach((card) => {
      const w = card.offsetWidth;
      const h = card.offsetHeight;
      if (w <= 0 || h <= 0) return;
      rects.push({
        x: Math.round(card.offsetLeft * 10) / 10,
        y: Math.round(card.offsetTop * 10) / 10,
        w: Math.round(w * 10) / 10,
        h: Math.round(h * 10) / 10,
        r: 15,
      });
    });
    return rects;
  }

  function reportLayoutNow() {
    const visible = items.length > 0;
    const measured = visible ? Math.ceil(Math.max(root.scrollHeight, root.getBoundingClientRect().height)) + 4 : 0;
    const h = visible ? Math.max(measured, 48) : 0;
    const rects = visible ? measureCardRects() : [];
    const key = `${visible}:${h}:${JSON.stringify(rects)}`;
    if (key === lastReportedKey) return;
    lastReportedKey = key;
    invoke("set_notifications_layout", { visible, height: h, rects }).catch(() => {});
  }

  function syncLayout() {
    // Measure immediately without relying on requestAnimationFrame (throttled when WebView2 is hidden).
    reportLayoutNow();
    if (layoutTimer) clearTimeout(layoutTimer);
    layoutTimer = setTimeout(() => {
      layoutTimer = null;
      reportLayoutNow();
    }, 60);
  }

  function render() {
    const activeIds = new Set(items.map((i) => i.id));
    Array.from(dismissTimers.keys()).forEach((id) => {
      if (!activeIds.has(id)) clearTimer(id);
    });
    Array.from(seenIds).forEach((id) => {
      if (!activeIds.has(id)) seenIds.delete(id);
    });

    const visibleItems = items.slice(-MAX_VISIBLE);
    root.innerHTML = "";

    visibleItems.forEach((item) => {
      const isNew = !seenIds.has(item.id);
      seenIds.add(item.id);
      const card = document.createElement("div");
      card.className = `toast-card toast-kind-${item.kind}${item.meta?.state === "completed" ? " toast-completed" : ""}${isNew ? " toast-enter" : ""}`;
      card.dataset.id = item.id;

      const iconWrap = document.createElement("div");
      iconWrap.className = "toast-icon";
      iconWrap.innerHTML = kindIconSvg(item);

      const body = document.createElement("div");
      body.className = "toast-body";

      const title = document.createElement("div");
      title.className = "toast-title";
      title.textContent = item.title || "";
      body.appendChild(title);

      if (item.message) {
        const msg = document.createElement("div");
        msg.className = "toast-message";
        msg.textContent = item.message;
        body.appendChild(msg);
      }

      if (item.kind === "download" && item.meta?.state === "in_progress") {
        const track = document.createElement("div");
        track.className = "dl-progress-track toast-progress";
        const fill = document.createElement("div");
        if (item.indeterminate || typeof item.progress !== "number") {
          fill.className = "dl-progress-fill indeterminate";
        } else {
          fill.className = "dl-progress-fill";
          fill.style.width = `${Math.max(2, Math.min(100, item.progress * 100)).toFixed(1)}%`;
        }
        track.appendChild(fill);
        body.appendChild(track);
      }

      if (item.actions && item.actions.length) {
        const actRow = document.createElement("div");
        actRow.className = "toast-actions";
        item.actions.forEach((act) => {
          const btn = document.createElement("button");
          btn.type = "button";
          btn.className = `toast-btn toast-btn-${act.variant || "secondary"}`;
          btn.textContent = act.label;
          btn.addEventListener("click", () => handleAction(item, act.id));
          actRow.appendChild(btn);
        });
        body.appendChild(actRow);
      }

      const closeBtn = document.createElement("button");
      closeBtn.type = "button";
      closeBtn.className = "toast-close";
      closeBtn.title = "Chiudi";
      closeBtn.setAttribute("aria-label", "Chiudi");
      closeBtn.innerHTML = `<svg width="11" height="11" viewBox="0 0 12 12" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round"><line x1="2.5" y1="2.5" x2="9.5" y2="9.5"/><line x1="9.5" y1="2.5" x2="2.5" y2="9.5"/></svg>`;
      closeBtn.addEventListener("click", () => {
        clearTimer(item.id);
        invoke("dismiss_notification", { id: item.id }).catch(() => {});
      });

      card.addEventListener("mouseenter", () => clearTimer(item.id));
      card.addEventListener("mouseleave", () => scheduleAutoDismiss(item));

      card.appendChild(iconWrap);
      card.appendChild(body);
      card.appendChild(closeBtn);
      root.appendChild(card);

      scheduleAutoDismiss(item);
    });

    syncLayout();
  }

  if (typeof ResizeObserver === "function") {
    new ResizeObserver(() => syncLayout()).observe(root);
  }

  async function init() {
    try {
      systemTheme = await invoke("get_system_theme");
      currentSettings = await invoke("get_settings");
      applyTheme();
      const loaded = await invoke("get_notifications");
      items = Array.isArray(loaded) ? loaded : [];
      render();
    } catch (e) {
      console.error("Notifications init error:", e);
    }

    listen("system-theme-changed", (event) => {
      systemTheme = event.payload || "dark";
      applyTheme();
    });

    listen("settings-updated", (event) => {
      if (!event.payload) return;
      currentSettings = event.payload;
      applyTheme();
    });

    listen("notifications-updated", (event) => {
      items = Array.isArray(event.payload) ? event.payload : [];
      render();
    });
  }

  init();
})();
