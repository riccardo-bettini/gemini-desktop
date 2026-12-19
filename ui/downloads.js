(function () {
  const { invoke } = window.__TAURI__.core;
  const { listen } = window.__TAURI__.event;

  const root = document.getElementById("downloads-root");
  const listEl = document.getElementById("downloads-list");
  const emptyEl = document.getElementById("downloads-empty");
  const clearBtn = document.getElementById("clear-downloads-btn");
  const countBadge = document.getElementById("downloads-count-badge");

  let systemTheme = "dark";
  let currentSettings = null;
  let lastOpenedAt = 0;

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

  function formatBytes(bytes) {
    if (!Number.isFinite(bytes) || bytes < 0) return "0 B";
    if (bytes < 1024) return `${bytes} B`;
    if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
    if (bytes < 1024 * 1024 * 1024) return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
    return `${(bytes / (1024 * 1024 * 1024)).toFixed(2)} GB`;
  }

  function makeIconBtn(title, svgHtml, onClick, extraClass) {
    const btn = document.createElement("button");
    btn.type = "button";
    btn.className = `dl-action-btn${extraClass ? ` ${extraClass}` : ""}`;
    btn.title = title;
    btn.setAttribute("aria-label", title);
    btn.innerHTML = svgHtml;
    btn.addEventListener("click", (e) => {
      e.stopPropagation();
      onClick();
    });
    return btn;
  }

  function itemStatusIconSvg(state) {
    if (state === "completed") {
      return `<svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.1" stroke-linecap="round" stroke-linejoin="round"><polyline points="20 6 9 17 4 12"/></svg>`;
    }
    if (state === "canceled" || state === "interrupted") {
      return `<svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"><line x1="6" y1="6" x2="18" y2="18"/><line x1="18" y1="6" x2="6" y2="18"/></svg>`;
    }
    return `<svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M12 4v11"/><path d="m7.5 11 4.5 4.5 4.5-4.5"/><path d="M5 19h14"/></svg>`;
  }

  function render(summary) {
    const items = (summary && summary.items) || [];
    const hasFinished = items.some((i) => i.state !== "in_progress");
    clearBtn.disabled = !hasFinished;

    if (countBadge) {
      if (items.length > 0) {
        countBadge.textContent = String(items.length);
        countBadge.hidden = false;
      } else {
        countBadge.hidden = true;
      }
    }

    if (!items.length) {
      listEl.innerHTML = "";
      listEl.hidden = true;
      emptyEl.hidden = false;
      return;
    }

    emptyEl.hidden = true;
    listEl.hidden = false;
    listEl.innerHTML = "";

    items.forEach((item) => {
      const row = document.createElement("div");
      row.className = `dl-item dl-state-${item.state}`;

      const iconChip = document.createElement("div");
      iconChip.className = "dl-item-icon";
      iconChip.innerHTML = itemStatusIconSvg(item.state);
      row.appendChild(iconChip);

      const info = document.createElement("div");
      info.className = "dl-item-info";

      const name = document.createElement("div");
      name.className = "dl-item-name";
      name.textContent = item.file_name || "file";
      name.title = item.path || item.file_name || "";
      info.appendChild(name);

      const meta = document.createElement("div");
      meta.className = "dl-item-meta";
      if (item.state === "in_progress") {
        if (item.total_bytes > 0) {
          const pct = Math.min(100, Math.round((item.bytes_received / item.total_bytes) * 100));
          meta.textContent = `${formatBytes(item.bytes_received)} di ${formatBytes(item.total_bytes)} • ${pct}%`;
        } else {
          meta.textContent = `${formatBytes(item.bytes_received)} scaricati...`;
        }
      } else if (item.state === "completed") {
        const sz = item.total_bytes > 0 ? item.total_bytes : item.bytes_received;
        meta.textContent = sz > 0 ? `Completato • ${formatBytes(sz)}` : "Completato";
      } else if (item.state === "canceled") {
        meta.textContent = "Annullato";
      } else {
        meta.textContent = "Interrotto";
      }
      info.appendChild(meta);

      if (item.state === "in_progress") {
        const bar = document.createElement("div");
        bar.className = "dl-progress-track";
        const fill = document.createElement("div");
        if (item.total_bytes > 0) {
          fill.className = "dl-progress-fill";
          const pct = Math.max(2, Math.min(100, (item.bytes_received / item.total_bytes) * 100));
          fill.style.width = `${pct.toFixed(1)}%`;
        } else {
          fill.className = "dl-progress-fill indeterminate";
        }
        bar.appendChild(fill);
        info.appendChild(bar);
      }

      const actions = document.createElement("div");
      actions.className = "dl-item-actions";

      if (item.state === "in_progress") {
        actions.appendChild(
          makeIconBtn(
            "Annulla download",
            `<svg width="13" height="13" viewBox="0 0 12 12" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round"><line x1="2.5" y1="2.5" x2="9.5" y2="9.5"/><line x1="9.5" y1="2.5" x2="2.5" y2="9.5"/></svg>`,
            () => invoke("cancel_download", { id: item.id }).catch(() => {}),
            "danger"
          )
        );
      } else {
        if (item.state === "completed") {
          actions.appendChild(
            makeIconBtn(
              "Apri file",
              `<svg width="13" height="13" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><path d="M14 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8z"/><polyline points="14 2 14 8 20 8"/></svg>`,
              () => invoke("open_download_file", { path: item.path }).catch(() => {})
            )
          );
          actions.appendChild(
            makeIconBtn(
              "Mostra nella cartella",
              `<svg width="13" height="13" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><path d="M22 19a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h5l2 3h9a2 2 0 0 1 2 2z"/></svg>`,
              () => invoke("show_download_in_folder", { path: item.path }).catch(() => {})
            )
          );
        }
        actions.appendChild(
          makeIconBtn(
            "Rimuovi dalla lista",
            `<svg width="12" height="12" viewBox="0 0 12 12" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round"><line x1="2.5" y1="2.5" x2="9.5" y2="9.5"/><line x1="9.5" y1="2.5" x2="2.5" y2="9.5"/></svg>`,
            () => invoke("remove_download_item", { id: item.id }).catch(() => {})
          )
        );
      }

      if (item.state === "completed") {
        row.classList.add("clickable");
        row.addEventListener("click", () => {
          invoke("open_download_file", { path: item.path }).catch(() => {});
        });
      }

      row.appendChild(info);
      row.appendChild(actions);
      listEl.appendChild(row);
    });
  }

  clearBtn.addEventListener("click", () => {
    invoke("clear_download_history").catch(() => {});
  });

  window.addEventListener("keydown", (e) => {
    if (e.key === "Escape") {
      invoke("toggle_downloads_popover", { open: false }).catch(() => {});
    }
  });

  window.addEventListener("blur", () => {
    if (Date.now() - lastOpenedAt < 220) return;
    invoke("toggle_downloads_popover", { open: false, fromBlur: true }).catch(() => {});
  });

  async function init() {
    try {
      systemTheme = await invoke("get_system_theme");
      currentSettings = await invoke("get_settings");
      applyTheme();
      const summary = await invoke("get_downloads");
      render(summary);
    } catch (e) {
      console.error("Downloads init error:", e);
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

    listen("downloads-updated", (event) => {
      render(event.payload);
    });

    listen("downloads-popover-changed", (event) => {
      if (event.payload) {
        lastOpenedAt = Date.now();
        invoke("get_downloads").then(render).catch(() => {});
      }
    });
  }

  init();
})();
