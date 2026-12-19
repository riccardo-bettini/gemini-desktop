(function () {
  const { invoke } = window.__TAURI__.core;
  const { listen } = window.__TAURI__.event;

  const menuRoot = document.getElementById("menu-root");
  const menuCard = document.getElementById("menu-card");
  const menuList = document.getElementById("menu-list");

  let settings = null;
  let currentKind = "";
  let currentViewMode = "pc";
  let systemTheme = "dark";
  let lastPerfSnapshot = null;
  let perfRefs = null;
  let perfDetailsOpen = false;
  let openedFromOverflow = false;
  let lastTransitionAt = 0;

  const AG_COLOR_SVG = `<svg class="ag-svg ag-svg-color" viewBox="0 0 24 24" xmlns="http://www.w3.org/2000/svg">
    <mask height="23" id="ag-pop-mask" maskUnits="userSpaceOnUse" width="24" x="0" y="1"><path d="M21.751 22.607c1.34 1.005 3.35.335 1.508-1.508C17.73 15.74 18.904 1 12.037 1 5.17 1 6.342 15.74.815 21.1c-2.01 2.009.167 2.511 1.507 1.506 5.192-3.517 4.857-9.714 9.715-9.714 4.857 0 4.522 6.197 9.714 9.715z" fill="#fff"></path></mask>
    <g mask="url(#ag-pop-mask)">
      <g filter="url(#ag-pop-f1)"><path d="M-1.018-3.992c-.408 3.591 2.686 6.89 6.91 7.37 4.225.48 7.98-2.043 8.387-5.633.408-3.59-2.686-6.89-6.91-7.37-4.225-.479-7.98 2.043-8.387 5.633z" fill="#FFE432"></path></g>
      <g filter="url(#ag-pop-f2)"><path d="M15.269 7.747c1.058 4.557 5.691 7.374 10.348 6.293 4.657-1.082 7.575-5.653 6.516-10.21-1.058-4.556-5.691-7.374-10.348-6.292-4.657 1.082-7.575 5.653-6.516 10.21z" fill="#FC413D"></path></g>
      <g filter="url(#ag-pop-f3)"><path d="M-12.443 10.804c1.338 4.703 7.36 7.11 13.453 5.378 6.092-1.733 9.947-6.95 8.61-11.652C8.282-.173 2.26-2.58-3.833-.848-9.925.884-13.78 6.1-12.443 10.804z" fill="#00B95C"></path></g>
      <g filter="url(#ag-pop-f4)"><path d="M-7.608 14.703c3.352 3.424 9.126 3.208 12.896-.483 3.77-3.69 4.108-9.459.756-12.883C2.69-2.087-3.083-1.871-6.853 1.82c-3.77 3.69-4.108 9.458-.755 12.883z" fill="#00B95C"></path></g>
      <g filter="url(#ag-pop-f5)"><path d="M9.932 27.617c1.04 4.482 5.384 7.303 9.7 6.3 4.316-1.002 6.971-5.448 5.93-9.93-1.04-4.483-5.384-7.304-9.7-6.301-4.316 1.002-6.971 5.448-5.93 9.93z" fill="#3186FF"></path></g>
      <g filter="url(#ag-pop-f6)"><path d="M2.572-8.185C.392-3.329 2.778 2.472 7.9 4.771c5.122 2.3 11.042.227 13.222-4.63 2.18-4.855-.205-10.656-5.327-12.955-5.122-2.3-11.042-.227-13.222 4.63z" fill="#FBBC04"></path></g>
      <g filter="url(#ag-pop-f7)"><path d="M-3.267 38.686c-5.277-2.072 3.742-19.117 5.984-24.83 2.243-5.712 8.34-8.664 13.616-6.592 5.278 2.071 11.533 13.482 9.29 19.195-2.242 5.713-23.613 14.298-28.89 12.227z" fill="#3186FF"></path></g>
      <g filter="url(#ag-pop-f8)"><path d="M28.71 17.471c-1.413 1.649-5.1.808-8.236-1.878-3.135-2.687-4.531-6.201-3.118-7.85 1.412-1.649 5.1-.808 8.235 1.878s4.532 6.2 3.119 7.85z" fill="#749BFF"></path></g>
      <g filter="url(#ag-pop-f9)"><path d="M18.163 9.077c5.81 3.93 12.502 4.19 14.946.577 2.443-3.612-.287-9.727-6.098-13.658-5.81-3.931-12.502-4.19-14.946-.577-2.443 3.612.287 9.727 6.098 13.658z" fill="#FC413D"></path></g>
      <g filter="url(#ag-pop-f10)"><path d="M-.915 2.684c-1.44 3.473-.97 6.967 1.05 7.804 2.02.837 4.824-1.3 6.264-4.772 1.44-3.473.97-6.967-1.05-7.804-2.02-.837-4.824 1.3-6.264 4.772z" fill="#FFEE48"></path></g>
    </g>
    <defs>
      <filter color-interpolation-filters="sRGB" filterUnits="userSpaceOnUse" height="17.587" id="ag-pop-f1" width="19.838" x="-3.288" y="-11.917"><feFlood flood-opacity="0" result="BackgroundImageFix"></feFlood><feBlend in="SourceGraphic" in2="BackgroundImageFix" result="shape"></feBlend><feGaussianBlur stdDeviation="1.117"></feGaussianBlur></filter>
      <filter color-interpolation-filters="sRGB" filterUnits="userSpaceOnUse" height="38.565" id="ag-pop-f2" width="38.9" x="4.251" y="-13.493"><feFlood flood-opacity="0" result="BackgroundImageFix"></feFlood><feBlend in="SourceGraphic" in2="BackgroundImageFix" result="shape"></feBlend><feGaussianBlur stdDeviation="5.4"></feGaussianBlur></filter>
      <filter color-interpolation-filters="sRGB" filterUnits="userSpaceOnUse" height="36.517" id="ag-pop-f3" width="40.955" x="-21.889" y="-10.592"><feFlood flood-opacity="0" result="BackgroundImageFix"></feFlood><feBlend in="SourceGraphic" in2="BackgroundImageFix" result="shape"></feBlend><feGaussianBlur stdDeviation="4.591"></feGaussianBlur></filter>
      <filter color-interpolation-filters="sRGB" filterUnits="userSpaceOnUse" height="36.595" id="ag-pop-f4" width="36.632" x="-19.099" y="-10.278"><feFlood flood-opacity="0" result="BackgroundImageFix"></feFlood><feBlend in="SourceGraphic" in2="BackgroundImageFix" result="shape"></feBlend><feGaussianBlur stdDeviation="4.591"></feGaussianBlur></filter>
      <filter color-interpolation-filters="sRGB" filterUnits="userSpaceOnUse" height="34.087" id="ag-pop-f5" width="33.533" x=".981" y="8.758"><feFlood flood-opacity="0" result="BackgroundImageFix"></feFlood><feBlend in="SourceGraphic" in2="BackgroundImageFix" result="shape"></feBlend><feGaussianBlur stdDeviation="4.363"></feGaussianBlur></filter>
      <filter color-interpolation-filters="sRGB" filterUnits="userSpaceOnUse" height="35.276" id="ag-pop-f6" width="35.978" x="-6.143" y="-21.659"><feFlood flood-opacity="0" result="BackgroundImageFix"></feFlood><feBlend in="SourceGraphic" in2="BackgroundImageFix" result="shape"></feBlend><feGaussianBlur stdDeviation="3.954"></feGaussianBlur></filter>
      <filter color-interpolation-filters="sRGB" filterUnits="userSpaceOnUse" height="46.523" id="ag-pop-f7" width="45.114" x="-11.96" y="-.46"><feFlood flood-opacity="0" result="BackgroundImageFix"></feFlood><feBlend in="SourceGraphic" in2="BackgroundImageFix" result="shape"></feBlend><feGaussianBlur stdDeviation="3.531"></feGaussianBlur></filter>
      <filter color-interpolation-filters="sRGB" filterUnits="userSpaceOnUse" height="24.054" id="ag-pop-f8" width="25.094" x="10.485" y=".58"><feFlood flood-opacity="0" result="BackgroundImageFix"></feFlood><feBlend in="SourceGraphic" in2="BackgroundImageFix" result="shape"></feBlend><feGaussianBlur stdDeviation="3.159"></feGaussianBlur></filter>
      <filter color-interpolation-filters="sRGB" filterUnits="userSpaceOnUse" height="30.007" id="ag-pop-f9" width="33.508" x="5.833" y="-12.467"><feFlood flood-opacity="0" result="BackgroundImageFix"></feFlood><feBlend in="SourceGraphic" in2="BackgroundImageFix" result="shape"></feBlend><feGaussianBlur stdDeviation="2.669"></feGaussianBlur></filter>
      <filter color-interpolation-filters="sRGB" filterUnits="userSpaceOnUse" height="26.151" id="ag-pop-f10" width="22.194" x="-8.355" y="-8.876"><feFlood flood-opacity="0" result="BackgroundImageFix"></feFlood><feBlend in="SourceGraphic" in2="BackgroundImageFix" result="shape"></feBlend><feGaussianBlur stdDeviation="3.303"></feGaussianBlur></filter>
    </defs>
  </svg>`;

  const AG_MONO_SVG = `<svg class="ag-svg ag-svg-mono" fill="currentColor" fill-rule="evenodd" viewBox="0 0 24 24" xmlns="http://www.w3.org/2000/svg">
    <path d="M21.751 22.607c1.34 1.005 3.35.335 1.508-1.508C17.73 15.74 18.904 1 12.037 1 5.17 1 6.342 15.74.815 21.1c-2.01 2.009.167 2.511 1.507 1.506 5.192-3.517 4.857-9.714 9.715-9.714 4.857 0 4.522 6.197 9.714 9.715z"></path>
  </svg>`;

  const FALLBACK_APP_SVG = `<svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round">
    <rect x="3" y="3" width="18" height="18" rx="4" />
    <path d="M8 12h8" />
    <path d="M12 8v8" />
  </svg>`;

  function resolveTheme(s) {
    if (!s) return systemTheme;
    if (s.theme_mode === "light" || s.theme_mode === "dark") return s.theme_mode;
    return systemTheme === "light" ? "light" : "dark";
  }

  function applyTheme() {
    menuRoot.setAttribute("data-theme", resolveTheme(settings));
  }

  function closeMenu() {
    return invoke("toggle_toolbar_menu", { open: false }).catch(() => {});
  }

  function syncHeight() {
    requestAnimationFrame(() => {
      if (!menuCard) return;
      const h = Math.ceil(menuCard.getBoundingClientRect().height) + 12;
      invoke("set_toolbar_menu_height", { height: Math.max(48, h) }).catch(() => {});
    });
  }

  function createAppIconEl(app) {
    const wrap = document.createElement("span");
    wrap.className = "tm-item-icon";
    if (app.id === "antigravity") {
      const iconId = settings && settings.app_icon ? settings.app_icon : "color";
      wrap.classList.add("tm-ag-icon");
      wrap.setAttribute("data-app-icon", iconId);
      wrap.innerHTML = AG_COLOR_SVG + AG_MONO_SVG;
    } else if (app.icon_data_url) {
      const img = document.createElement("img");
      img.src = app.icon_data_url;
      img.alt = "";
      img.draggable = false;
      img.className = "tm-app-img";
      wrap.appendChild(img);
    } else {
      wrap.innerHTML = FALLBACK_APP_SVG;
    }
    return wrap;
  }

  function createAppButton(app) {
    const btn = document.createElement("button");
    btn.type = "button";
    btn.className = "tm-item";
    btn.setAttribute("role", "menuitem");
    btn.appendChild(createAppIconEl(app));
    const label = document.createElement("span");
    label.className = "tm-item-label";
    label.textContent = app.name || "App";
    btn.appendChild(label);
    btn.addEventListener("click", async () => {
      await closeMenu();
      invoke("launch_external_app", {
        id: app.id,
        path: app.path || null,
        name: app.name || null,
      }).catch((e) => console.error("launch_external_app error:", e));
    });
    return btn;
  }

  function addSectionHeader(text) {
    const hdr = document.createElement("div");
    hdr.className = "tm-section-label";
    hdr.textContent = text;
    menuList.appendChild(hdr);
  }

  function addDividerIfNeeded() {
    if (menuList.children.length > 0 && !menuList.lastElementChild.classList.contains("tm-divider")) {
      const div = document.createElement("div");
      div.className = "tm-divider";
      menuList.appendChild(div);
    }
  }

  function createActionItem(svgHtml, labelText, onClick) {
    const btn = document.createElement("button");
    btn.type = "button";
    btn.className = "tm-item";
    btn.setAttribute("role", "menuitem");
    const icon = document.createElement("span");
    icon.className = "tm-item-icon";
    icon.innerHTML = svgHtml;
    const label = document.createElement("span");
    label.className = "tm-item-label";
    label.textContent = labelText;
    btn.appendChild(icon);
    btn.appendChild(label);
    btn.addEventListener("mousedown", (e) => e.stopPropagation());
    btn.addEventListener("click", (e) => {
      e.stopPropagation();
      onClick(e);
    });
    return btn;
  }

  function createViewModeRow() {
    const row = document.createElement("div");
    row.className = "tm-view-mode-row";

    const makeBtn = (mode, labelText, svgHtml) => {
      const b = document.createElement("button");
      b.type = "button";
      b.className = "tm-vm-btn" + (currentViewMode === mode ? " active" : "");
      b.innerHTML = `${svgHtml}<span>${labelText}</span>`;
      b.addEventListener("click", async () => {
        await closeMenu();
        invoke("set_view_mode", { mode }).catch((e) => console.error("set_view_mode error:", e));
      });
      return b;
    };

    row.appendChild(
      makeBtn(
        "pc",
        "Desktop",
        `<svg width="13" height="13" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><rect x="2" y="3" width="20" height="14" rx="2" ry="2" /><line x1="8" y1="21" x2="16" y2="21" /><line x1="12" y1="17" x2="12" y2="21" /></svg>`
      )
    );
    row.appendChild(
      makeBtn(
        "phone",
        "Mobile",
        `<svg width="12.5" height="12.5" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><rect x="6" y="2" width="12" height="20" rx="2.5" ry="2.5" /><line x1="11" y1="18" x2="13" y2="18" /></svg>`
      )
    );
    return row;
  }

  function formatNetRate(kbps) {
    const val = Number(kbps) || 0;
    if (val >= 1024) {
      return `${(val / 1024).toFixed(2)} MB/s`;
    }
    if (val >= 100) {
      return `${val.toFixed(0)} KB/s`;
    }
    return `${val.toFixed(1)} KB/s`;
  }

  function formatMb(mb) {
    const val = Number(mb) || 0;
    return val >= 1024 ? `${(val / 1024).toFixed(2)} GB` : `${val.toFixed(val >= 100 ? 0 : 1)} MB`;
  }

  function formatPct(pct) {
    const val = Math.max(0, Math.min(100, Number(pct) || 0));
    if (val >= 10) return `${val.toFixed(0)}%`;
    return `${val.toFixed(1)}%`;
  }

  function renderPerfProcessRows(processes, totalPrivateMb) {
    if (!perfRefs || !perfRefs.procList) return;
    const list = perfRefs.procList;
    list.innerHTML = "";
    const arr = Array.isArray(processes) ? processes : [];
    if (arr.length === 0) {
      const empty = document.createElement("div");
      empty.className = "perf-proc-empty";
      empty.textContent = "Nessun processo rilevato";
      list.appendChild(empty);
      return;
    }

    const appTotal = Math.max(totalPrivateMb, 0.1);
    const maxProc = Math.max(arr[0]?.private_mb || 1, 1);
    for (const proc of arr) {
      const row = document.createElement("div");
      row.className = "perf-proc-row";

      const top = document.createElement("div");
      top.className = "perf-proc-row-top";

      const left = document.createElement("div");
      left.className = "perf-proc-name-wrap";

      const dot = document.createElement("span");
      dot.className = `perf-proc-dot is-${proc.category || "other"}`;

      const name = document.createElement("span");
      name.className = "perf-proc-name";
      name.textContent = proc.label || proc.name || `PID ${proc.pid}`;
      name.title = `${proc.label || proc.name || ""} (PID ${proc.pid})`;

      left.appendChild(dot);
      left.appendChild(name);

      const sharePct = Math.max(0, Math.min(100, ((Number(proc.private_mb) || 0) / appTotal) * 100));
      const ramWrap = document.createElement("span");
      ramWrap.className = "perf-proc-ram-wrap";
      const ram = document.createElement("span");
      ram.className = "perf-proc-ram";
      ram.textContent = formatMb(proc.private_mb);
      const ramShare = document.createElement("span");
      ramShare.className = "perf-proc-share";
      ramShare.textContent = `${sharePct >= 10 ? sharePct.toFixed(0) : sharePct.toFixed(1)}%`;
      ramWrap.appendChild(ram);
      ramWrap.appendChild(ramShare);
      ramWrap.title = `Privata: ${formatMb(proc.private_mb)} (${sharePct.toFixed(1)}% dell'app) · Condivisa: ${formatMb(proc.shared_mb)} · PID: ${proc.pid}`;

      top.appendChild(left);
      top.appendChild(ramWrap);

      const meta = document.createElement("div");
      meta.className = "perf-proc-meta";
      const pidEl = document.createElement("span");
      pidEl.textContent = `PID ${proc.pid}`;
      const rightMeta = document.createElement("span");
      const cpu = Number(proc.cpu_percent) || 0;
      rightMeta.textContent = cpu >= 0.1 ? `CPU ${cpu.toFixed(1)}%` : `Cond. ${formatMb(proc.shared_mb)}`;
      meta.appendChild(pidEl);
      meta.appendChild(rightMeta);

      const barTrack = document.createElement("div");
      barTrack.className = "perf-proc-bar-track";
      const barFill = document.createElement("div");
      barFill.className = `perf-proc-bar-fill is-${proc.category || "other"}`;
      const pct = Math.max(proc.private_mb > 0 ? 3 : 0, Math.min(100, (proc.private_mb / maxProc) * 100));
      barFill.style.width = `${pct.toFixed(1)}%`;
      barTrack.appendChild(barFill);

      row.appendChild(top);
      row.appendChild(meta);
      row.appendChild(barTrack);
      list.appendChild(row);
    }
  }

  function updatePerfUI(snap) {
    if (!perfRefs || !snap) return;
    const ramMb = Number(snap.ram_mb) || 0;
    const sharedMb = Number(snap.ram_shared_mb) || 0;
    const totalRamMb = Number(snap.ram_total_mb) || 0;
    const ramPct =
      Number(snap.ram_percent) > 0
        ? Math.max(0, Math.min(100, Number(snap.ram_percent)))
        : totalRamMb > 0
          ? Math.max(0, Math.min(100, (ramMb / totalRamMb) * 100))
          : 0;
    const cpuPct = Math.max(0, Math.min(100, Number(snap.cpu_percent) || 0));
    const gpuPct = Math.max(0, Math.min(100, Number(snap.gpu_percent) || 0));
    const gpuAvail = Boolean(snap.gpu_available);
    const down = formatNetRate(snap.net_down_kbps);
    const up = formatNetRate(snap.net_up_kbps);
    const procs = Number(snap.process_count) || 0;

    perfRefs.ramVal.textContent = formatMb(ramMb);
    perfRefs.ramPct.textContent = totalRamMb > 0 ? formatPct(ramPct) : "—";
    // Keep bar responsive even when an app uses 1–3% of a 16–32 GB PC while still representing real usage
    const ramBarW = totalRamMb > 0 ? Math.max(ramMb > 0 ? 3 : 0, Math.min(100, ramPct)) : Math.max(4, Math.min(100, (ramMb / 1200) * 100));
    perfRefs.ramBar.style.width = `${ramBarW.toFixed(1)}%`;
    perfRefs.ramSharedVal.textContent = totalRamMb > 0
      ? `Cond. ${formatMb(sharedMb)} · su ${formatMb(totalRamMb)}`
      : `Condivisa ${formatMb(sharedMb)}`;

    perfRefs.cpuVal.textContent = formatPct(cpuPct);
    perfRefs.cpuBar.style.width = `${Math.max(cpuPct > 0 ? 3 : 0, cpuPct).toFixed(1)}%`;

    perfRefs.gpuVal.textContent = gpuAvail ? formatPct(gpuPct) : "N/D";
    perfRefs.gpuBar.style.width = gpuAvail ? `${Math.max(gpuPct > 0 ? 3 : 0, gpuPct).toFixed(1)}%` : "0%";

    perfRefs.netDown.textContent = down;
    perfRefs.netUp.textContent = up;
    perfRefs.procBadge.textContent = procs > 0 ? `${procs} proc.` : "Live";
    perfRefs.procCountInline.textContent = procs > 0 ? String(procs) : "";

    if (perfDetailsOpen) {
      renderPerfProcessRows(snap.processes, ramMb);
      syncHeight();
    }
  }

  function renderPerfPanel() {
    const wrap = document.createElement("div");
    wrap.className = "perf-panel";

    // Header
    const header = document.createElement("div");
    header.className = "perf-header";

    const headerLeft = document.createElement("div");
    headerLeft.className = "perf-header-left";

    if (openedFromOverflow) {
      const backBtn = document.createElement("button");
      backBtn.type = "button";
      backBtn.className = "perf-back-btn";
      backBtn.title = "Torna al menu";
      backBtn.setAttribute("aria-label", "Torna al menu");
      backBtn.innerHTML = `<svg width="13" height="13" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M10 3.5L5.5 8L10 12.5"/></svg>`;
      backBtn.addEventListener("mousedown", (e) => e.stopPropagation());
      backBtn.addEventListener("click", (e) => {
        e.stopPropagation();
        lastTransitionAt = Date.now();
        openedFromOverflow = false;
        currentKind = "overflow";
        render();
        invoke("toggle_toolbar_menu", { kind: "overflow", open: true }).catch(() => {});
      });
      headerLeft.appendChild(backBtn);
    }

    const liveDot = document.createElement("span");
    liveDot.className = "perf-live-dot";
    liveDot.setAttribute("aria-hidden", "true");

    const title = document.createElement("span");
    title.className = "perf-title";
    title.textContent = "Prestazioni";

    headerLeft.appendChild(liveDot);
    headerLeft.appendChild(title);

    const procBadge = document.createElement("span");
    procBadge.className = "perf-proc-badge";
    procBadge.textContent = "Avvio…";

    header.appendChild(headerLeft);
    header.appendChild(procBadge);
    wrap.appendChild(header);

    // RAM primary card (MB + % clearly paired)
    const ramCard = document.createElement("div");
    ramCard.className = "perf-metric perf-ram-card";

    const ramTop = document.createElement("div");
    ramTop.className = "perf-metric-top";

    const ramLabelWrap = document.createElement("span");
    ramLabelWrap.className = "perf-label-wrap";
    ramLabelWrap.innerHTML = `<span class="perf-icon-chip is-ram"><svg width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><rect x="3" y="6" width="18" height="12" rx="2"/><path d="M7 10v4M11 10v4M15 10v4M19 10v4"/></svg></span><span class="perf-metric-label">RAM privata</span>`;

    const ramValueGroup = document.createElement("span");
    ramValueGroup.className = "perf-ram-values";
    const ramVal = document.createElement("span");
    ramVal.className = "perf-metric-value is-lg";
    ramVal.textContent = "—";
    const ramPct = document.createElement("span");
    ramPct.className = "perf-pct-pill is-ram";
    ramPct.textContent = "—";
    ramValueGroup.appendChild(ramVal);
    ramValueGroup.appendChild(ramPct);

    ramTop.appendChild(ramLabelWrap);
    ramTop.appendChild(ramValueGroup);

    const ramTrack = document.createElement("div");
    ramTrack.className = "perf-bar-track";
    const ramBar = document.createElement("div");
    ramBar.className = "perf-bar-fill is-ram";
    ramTrack.appendChild(ramBar);

    const ramSharedVal = document.createElement("div");
    ramSharedVal.className = "perf-sub-row";
    ramSharedVal.textContent = "Condivisa —";

    ramCard.appendChild(ramTop);
    ramCard.appendChild(ramTrack);
    ramCard.appendChild(ramSharedVal);
    wrap.appendChild(ramCard);

    // Compact 2-column grid for CPU and GPU
    const duoGrid = document.createElement("div");
    duoGrid.className = "perf-duo-grid";

    const makeCompactMetric = (labelText, variant, iconSvg) => {
      const card = document.createElement("div");
      card.className = "perf-metric perf-compact-card";
      const top = document.createElement("div");
      top.className = "perf-metric-top";
      const lblWrap = document.createElement("span");
      lblWrap.className = "perf-label-wrap";
      lblWrap.innerHTML = `<span class="perf-icon-chip is-${variant}">${iconSvg}</span><span class="perf-metric-label">${labelText}</span>`;
      const val = document.createElement("span");
      val.className = "perf-metric-value";
      val.textContent = "—";
      top.appendChild(lblWrap);
      top.appendChild(val);
      const track = document.createElement("div");
      track.className = "perf-bar-track";
      const fill = document.createElement("div");
      fill.className = `perf-bar-fill is-${variant}`;
      track.appendChild(fill);
      card.appendChild(top);
      card.appendChild(track);
      return { card, val, fill };
    };

    const cpu = makeCompactMetric(
      "CPU",
      "cpu",
      `<svg width="11" height="11" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><rect x="6" y="6" width="12" height="12" rx="2"/><path d="M9 1v3M15 1v3M9 20v3M15 20v3M1 9h3M1 15h3M20 9h3M20 15h3"/></svg>`
    );
    const gpu = makeCompactMetric(
      "GPU",
      "gpu",
      `<svg width="11" height="11" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><polygon points="13 2 3 14 12 14 11 22 21 10 12 10 13 2"/></svg>`
    );

    duoGrid.appendChild(cpu.card);
    duoGrid.appendChild(gpu.card);
    wrap.appendChild(duoGrid);

    // Network card
    const netCard = document.createElement("div");
    netCard.className = "perf-metric perf-net-card";
    const netTop = document.createElement("div");
    netTop.className = "perf-metric-top";
    const netLblWrap = document.createElement("span");
    netLblWrap.className = "perf-label-wrap";
    netLblWrap.innerHTML = `<span class="perf-icon-chip is-net"><svg width="11" height="11" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M12 3v18M7 8l5-5 5 5M7 16l5 5 5-5"/></svg></span><span class="perf-metric-label">Rete</span>`;
    netTop.appendChild(netLblWrap);

    const netVals = document.createElement("div");
    netVals.className = "perf-net-values";
    const downWrap = document.createElement("span");
    downWrap.className = "perf-net-pair";
    downWrap.innerHTML = `<span class="perf-arrow is-down">↓</span>`;
    const netDown = document.createElement("span");
    netDown.textContent = "0.0 KB/s";
    downWrap.appendChild(netDown);
    const upWrap = document.createElement("span");
    upWrap.className = "perf-net-pair";
    upWrap.innerHTML = `<span class="perf-arrow is-up">↑</span>`;
    const netUp = document.createElement("span");
    netUp.textContent = "0.0 KB/s";
    upWrap.appendChild(netUp);
    netVals.appendChild(downWrap);
    netVals.appendChild(upWrap);
    netCard.appendChild(netTop);
    netCard.appendChild(netVals);
    wrap.appendChild(netCard);

    // Expandable "Dettaglio processi" accordion
    const detailsWrap = document.createElement("div");
    detailsWrap.className = "perf-details-wrap";

    const detailsToggle = document.createElement("button");
    detailsToggle.type = "button";
    detailsToggle.className = "perf-details-toggle" + (perfDetailsOpen ? " open" : "");
    detailsToggle.setAttribute("aria-expanded", String(perfDetailsOpen));

    const toggleLeft = document.createElement("span");
    toggleLeft.className = "perf-details-toggle-left";
    const toggleLabel = document.createElement("span");
    toggleLabel.textContent = "Dettaglio processi";
    const procCountInline = document.createElement("span");
    procCountInline.className = "perf-details-count";
    toggleLeft.appendChild(toggleLabel);
    toggleLeft.appendChild(procCountInline);

    const chevron = document.createElement("span");
    chevron.className = "perf-details-chevron";
    chevron.innerHTML = `<svg width="11" height="11" viewBox="0 0 12 12" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"><path d="M2.5 4.5L6 8L9.5 4.5"/></svg>`;

    detailsToggle.appendChild(toggleLeft);
    detailsToggle.appendChild(chevron);

    const procList = document.createElement("div");
    procList.className = "perf-proc-list";
    procList.hidden = !perfDetailsOpen;

    detailsToggle.addEventListener("mousedown", (e) => e.stopPropagation());
    detailsToggle.addEventListener("click", (e) => {
      e.stopPropagation();
      perfDetailsOpen = !perfDetailsOpen;
      detailsToggle.classList.toggle("open", perfDetailsOpen);
      detailsToggle.setAttribute("aria-expanded", String(perfDetailsOpen));
      procList.hidden = !perfDetailsOpen;
      if (perfDetailsOpen && lastPerfSnapshot) {
        renderPerfProcessRows(lastPerfSnapshot.processes, Number(lastPerfSnapshot.ram_mb) || 0);
      }
      syncHeight();
    });

    detailsWrap.appendChild(detailsToggle);
    detailsWrap.appendChild(procList);
    wrap.appendChild(detailsWrap);

    const footer = document.createElement("div");
    footer.className = "perf-footer";
    footer.textContent = "Aggiornamento live 1s · si arresta alla chiusura";
    wrap.appendChild(footer);

    perfRefs = {
      procBadge,
      procCountInline,
      procList,
      ramVal,
      ramPct,
      ramBar,
      ramSharedVal,
      cpuVal: cpu.val,
      cpuBar: cpu.fill,
      gpuVal: gpu.val,
      gpuBar: gpu.fill,
      netDown,
      netUp,
    };

    if (lastPerfSnapshot) {
      updatePerfUI(lastPerfSnapshot);
    }

    return wrap;
  }

  function render() {
    if (!menuList) return;
    menuList.innerHTML = "";
    perfRefs = null;

    const apps = (settings && Array.isArray(settings.external_apps) ? settings.external_apps : []).filter(
      (a) => a.enabled !== false
    );

    if (currentKind === "perf") {
      menuList.appendChild(renderPerfPanel());
      invoke("get_perf_snapshot")
        .then((snap) => {
          lastPerfSnapshot = snap;
          if (currentKind === "perf") updatePerfUI(snap);
        })
        .catch(() => {});
    } else if (currentKind === "apps") {
      addSectionHeader("App esterne");
      if (apps.length === 0) {
        const empty = document.createElement("div");
        empty.className = "tm-empty";
        empty.textContent = "Nessuna app abilitata";
        menuList.appendChild(empty);
      } else {
        for (const app of apps) {
          menuList.appendChild(createAppButton(app));
        }
      }
    } else if (currentKind === "overflow") {
      const items = (settings && Array.isArray(settings.toolbar_items) ? settings.toolbar_items : []).filter(
        (i) => i.visible === false
      );
      if (items.length === 0) {
        closeMenu();
        return;
      } else {
        for (const item of items) {
          if (item.id === "apps") {
            if (apps.length > 0) {
              addDividerIfNeeded();
              addSectionHeader("App esterne");
              for (const app of apps) {
                menuList.appendChild(createAppButton(app));
              }
            }
          } else if (item.id === "view_mode") {
            addDividerIfNeeded();
            addSectionHeader("Visualizzazione");
            menuList.appendChild(createViewModeRow());
          } else if (item.id === "perf") {
            addDividerIfNeeded();
            menuList.appendChild(
              createActionItem(
                `<svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><path d="M22 12h-4l-3 7-6-14-3 7H2" /></svg>`,
                "Prestazioni",
                () => {
                  lastTransitionAt = Date.now();
                  openedFromOverflow = true;
                  currentKind = "perf";
                  render();
                  invoke("toggle_toolbar_menu", { kind: "perf", open: true }).catch(() => {});
                }
              )
            );
          } else if (item.id === "downloads") {
            addDividerIfNeeded();
            menuList.appendChild(
              createActionItem(
                `<svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><path d="M12 3v12" /><path d="m7 10 5 5 5-5" /><path d="M5 19h14" /></svg>`,
                "Download",
                async () => {
                  await closeMenu();
                  invoke("toggle_downloads_popover", { open: true }).catch(() => {});
                }
              )
            );
          } else if (item.id === "settings") {
            addDividerIfNeeded();
            menuList.appendChild(
              createActionItem(
                `<svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="3"></circle><path d="M19.4 15a1.65 1.65 0 0 0 .33 1.82l.06.06a2 2 0 1 1-2.83 2.83l-.06-.06a1.65 1.65 0 0 0-1.82-.33 1.65 1.65 0 0 0-1 1.51V21a2 2 0 1 1-4 0v-.09a1.65 1.65 0 0 0-1-1.51 1.65 1.65 0 0 0-1.82.33l-.06.06a2 2 0 1 1-2.83-2.83l.06-.06a1.65 1.65 0 0 0 .33-1.82 1.65 1.65 0 0 0-1.51-1H3a2 2 0 1 1 0-4h.09a1.65 1.65 0 0 0 1.51-1 1.65 1.65 0 0 0-.33-1.82l-.06-.06a2 2 0 1 1 2.83-2.83l.06.06a1.65 1.65 0 0 0 1.82.33h.09a1.65 1.65 0 0 0 1-1.51V3a2 2 0 1 1 4 0v.09a1.65 1.65 0 0 0 1 1.51 1.65 1.65 0 0 0 1.82-.33l.06-.06a2 2 0 1 1 2.83 2.83l-.06.06a1.65 1.65 0 0 0-.33 1.82v.09a1.65 1.65 0 0 0 1.51 1H21a2 2 0 1 1 0 4h-.09a1.65 1.65 0 0 0-1.51 1z"></path></svg>`,
                "Impostazioni",
                async () => {
                  await closeMenu();
                  invoke("set_preview_open", { open: true }).catch(() => {});
                }
              )
            );
          }
        }
      }
    }

    syncHeight();
  }

  window.addEventListener("blur", () => {
    if (Date.now() - lastTransitionAt < 280) return;
    invoke("toggle_toolbar_menu", { open: false, fromBlur: true }).catch(() => {});
  });

  window.addEventListener("keydown", (e) => {
    if (e.key === "Escape") {
      closeMenu();
    }
  });

  async function init() {
    try {
      const [s, sysTheme, vm] = await Promise.all([
        invoke("get_settings"),
        invoke("get_system_theme"),
        invoke("get_view_mode").catch(() => "pc"),
      ]);
      settings = s;
      systemTheme = sysTheme === "light" ? "light" : "dark";
      currentViewMode = vm === "phone" ? "phone" : "pc";
      applyTheme();
      render();
    } catch (e) {
      console.error("toolbar_menu init error:", e);
    }

    await listen("settings-updated", (ev) => {
      if (ev.payload) {
        settings = ev.payload;
        applyTheme();
        render();
      }
    });

    await listen("settings-preview", (ev) => {
      if (ev.payload) {
        settings = ev.payload;
        applyTheme();
        render();
      }
    });

    await listen("view-mode-changed", (ev) => {
      currentViewMode = ev.payload === "phone" ? "phone" : "pc";
      if (currentKind === "overflow") render();
    });

    await listen("toolbar-menu-changed", (ev) => {
      const payload = ev.payload || {};
      const nextKind = payload.kind || "";
      if (nextKind) {
        lastTransitionAt = Date.now();
        if (nextKind !== "perf") {
          openedFromOverflow = false;
        }
        currentKind = nextKind;
        render();
      } else {
        openedFromOverflow = false;
        currentKind = "";
      }
    });

    await listen("system-theme-changed", (ev) => {
      systemTheme = String(ev.payload).toLowerCase() === "light" ? "light" : "dark";
      applyTheme();
    });

    await listen("perf-updated", (ev) => {
      if (!ev.payload) return;
      lastPerfSnapshot = ev.payload;
      if (currentKind === "perf") {
        updatePerfUI(ev.payload);
      }
    });
  }

  init();
})();
