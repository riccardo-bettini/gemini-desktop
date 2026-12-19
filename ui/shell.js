(function () {
  const { invoke } = window.__TAURI__.core;
  const { listen } = window.__TAURI__.event;
  const { getCurrentWindow } = window.__TAURI__.window;

  const appWin = getCurrentWindow();
  const shellRoot = document.getElementById("shell-root");
  const titlebar = document.getElementById("titlebar");
  const appBrand = document.querySelector(".app-brand");
  const dragRegion = document.getElementById("drag-region");
  const appBrandIcon = document.getElementById("app-brand-icon");
  const pinBadge = document.getElementById("pin-badge");
  const windowControls = document.querySelector(".window-controls");
  const toolbarActions = document.getElementById("toolbar-actions");
  const toolbarItemApps = document.getElementById("toolbar-item-apps");
  const appsExpandedList = document.getElementById("apps-expanded-list");
  const appsMenuBtn = document.getElementById("apps-menu-btn");
  const viewModeToggle = document.getElementById("view-mode-toggle");
  const viewModePcBtn = document.getElementById("view-mode-pc");
  const viewModePhoneBtn = document.getElementById("view-mode-phone");
  const perfBtn = document.getElementById("perf-btn");
  const downloadsBtn = document.getElementById("downloads-btn");
  const dlRingFill = document.getElementById("dl-ring-fill");
  const settingsBtn = document.getElementById("settings-btn");
  const overflowMenuBtn = document.getElementById("overflow-menu-btn");
  const minBtn = document.getElementById("min-btn");
  const maxBtn = document.getElementById("max-btn");
  const closeBtn = document.getElementById("close-btn");

  const DL_RING_CIRCUMFERENCE = 2 * Math.PI * 10; // r=10 in viewBox 24x24
  const CANONICAL_TOOLBAR_IDS = ["apps", "view_mode", "perf", "downloads", "settings"];
  const MIN_DRAG_GAP = 42;

  const AG_COLOR_SVG = `<svg class="ag-svg ag-svg-color" viewBox="0 0 24 24" xmlns="http://www.w3.org/2000/svg">
    <mask height="23" id="ag-tb-mask" maskUnits="userSpaceOnUse" width="24" x="0" y="1"><path d="M21.751 22.607c1.34 1.005 3.35.335 1.508-1.508C17.73 15.74 18.904 1 12.037 1 5.17 1 6.342 15.74.815 21.1c-2.01 2.009.167 2.511 1.507 1.506 5.192-3.517 4.857-9.714 9.715-9.714 4.857 0 4.522 6.197 9.714 9.715z" fill="#fff"></path></mask>
    <g mask="url(#ag-tb-mask)">
      <g filter="url(#ag-tb-f1)"><path d="M-1.018-3.992c-.408 3.591 2.686 6.89 6.91 7.37 4.225.48 7.98-2.043 8.387-5.633.408-3.59-2.686-6.89-6.91-7.37-4.225-.479-7.98 2.043-8.387 5.633z" fill="#FFE432"></path></g>
      <g filter="url(#ag-tb-f2)"><path d="M15.269 7.747c1.058 4.557 5.691 7.374 10.348 6.293 4.657-1.082 7.575-5.653 6.516-10.21-1.058-4.556-5.691-7.374-10.348-6.292-4.657 1.082-7.575 5.653-6.516 10.21z" fill="#FC413D"></path></g>
      <g filter="url(#ag-tb-f3)"><path d="M-12.443 10.804c1.338 4.703 7.36 7.11 13.453 5.378 6.092-1.733 9.947-6.95 8.61-11.652C8.282-.173 2.26-2.58-3.833-.848-9.925.884-13.78 6.1-12.443 10.804z" fill="#00B95C"></path></g>
      <g filter="url(#ag-tb-f4)"><path d="M-7.608 14.703c3.352 3.424 9.126 3.208 12.896-.483 3.77-3.69 4.108-9.459.756-12.883C2.69-2.087-3.083-1.871-6.853 1.82c-3.77 3.69-4.108 9.458-.755 12.883z" fill="#00B95C"></path></g>
      <g filter="url(#ag-tb-f5)"><path d="M9.932 27.617c1.04 4.482 5.384 7.303 9.7 6.3 4.316-1.002 6.971-5.448 5.93-9.93-1.04-4.483-5.384-7.304-9.7-6.301-4.316 1.002-6.971 5.448-5.93 9.93z" fill="#3186FF"></path></g>
      <g filter="url(#ag-tb-f6)"><path d="M2.572-8.185C.392-3.329 2.778 2.472 7.9 4.771c5.122 2.3 11.042.227 13.222-4.63 2.18-4.855-.205-10.656-5.327-12.955-5.122-2.3-11.042-.227-13.222 4.63z" fill="#FBBC04"></path></g>
      <g filter="url(#ag-tb-f7)"><path d="M-3.267 38.686c-5.277-2.072 3.742-19.117 5.984-24.83 2.243-5.712 8.34-8.664 13.616-6.592 5.278 2.071 11.533 13.482 9.29 19.195-2.242 5.713-23.613 14.298-28.89 12.227z" fill="#3186FF"></path></g>
      <g filter="url(#ag-tb-f8)"><path d="M28.71 17.471c-1.413 1.649-5.1.808-8.236-1.878-3.135-2.687-4.531-6.201-3.118-7.85 1.412-1.649 5.1-.808 8.235 1.878s4.532 6.2 3.119 7.85z" fill="#749BFF"></path></g>
      <g filter="url(#ag-tb-f9)"><path d="M18.163 9.077c5.81 3.93 12.502 4.19 14.946.577 2.443-3.612-.287-9.727-6.098-13.658-5.81-3.931-12.502-4.19-14.946-.577-2.443 3.612.287 9.727 6.098 13.658z" fill="#FC413D"></path></g>
      <g filter="url(#ag-tb-f10)"><path d="M-.915 2.684c-1.44 3.473-.97 6.967 1.05 7.804 2.02.837 4.824-1.3 6.264-4.772 1.44-3.473.97-6.967-1.05-7.804-2.02-.837-4.824 1.3-6.264 4.772z" fill="#FFEE48"></path></g>
    </g>
    <defs>
      <filter color-interpolation-filters="sRGB" filterUnits="userSpaceOnUse" height="17.587" id="ag-tb-f1" width="19.838" x="-3.288" y="-11.917"><feFlood flood-opacity="0" result="BackgroundImageFix"></feFlood><feBlend in="SourceGraphic" in2="BackgroundImageFix" result="shape"></feBlend><feGaussianBlur stdDeviation="1.117"></feGaussianBlur></filter>
      <filter color-interpolation-filters="sRGB" filterUnits="userSpaceOnUse" height="38.565" id="ag-tb-f2" width="38.9" x="4.251" y="-13.493"><feFlood flood-opacity="0" result="BackgroundImageFix"></feFlood><feBlend in="SourceGraphic" in2="BackgroundImageFix" result="shape"></feBlend><feGaussianBlur stdDeviation="5.4"></feGaussianBlur></filter>
      <filter color-interpolation-filters="sRGB" filterUnits="userSpaceOnUse" height="36.517" id="ag-tb-f3" width="40.955" x="-21.889" y="-10.592"><feFlood flood-opacity="0" result="BackgroundImageFix"></feFlood><feBlend in="SourceGraphic" in2="BackgroundImageFix" result="shape"></feBlend><feGaussianBlur stdDeviation="4.591"></feGaussianBlur></filter>
      <filter color-interpolation-filters="sRGB" filterUnits="userSpaceOnUse" height="36.595" id="ag-tb-f4" width="36.632" x="-19.099" y="-10.278"><feFlood flood-opacity="0" result="BackgroundImageFix"></feFlood><feBlend in="SourceGraphic" in2="BackgroundImageFix" result="shape"></feBlend><feGaussianBlur stdDeviation="4.591"></feGaussianBlur></filter>
      <filter color-interpolation-filters="sRGB" filterUnits="userSpaceOnUse" height="34.087" id="ag-tb-f5" width="33.533" x=".981" y="8.758"><feFlood flood-opacity="0" result="BackgroundImageFix"></feFlood><feBlend in="SourceGraphic" in2="BackgroundImageFix" result="shape"></feBlend><feGaussianBlur stdDeviation="4.363"></feGaussianBlur></filter>
      <filter color-interpolation-filters="sRGB" filterUnits="userSpaceOnUse" height="35.276" id="ag-tb-f6" width="35.978" x="-6.143" y="-21.659"><feFlood flood-opacity="0" result="BackgroundImageFix"></feFlood><feBlend in="SourceGraphic" in2="BackgroundImageFix" result="shape"></feBlend><feGaussianBlur stdDeviation="3.954"></feGaussianBlur></filter>
      <filter color-interpolation-filters="sRGB" filterUnits="userSpaceOnUse" height="46.523" id="ag-tb-f7" width="45.114" x="-11.96" y="-.46"><feFlood flood-opacity="0" result="BackgroundImageFix"></feFlood><feBlend in="SourceGraphic" in2="BackgroundImageFix" result="shape"></feBlend><feGaussianBlur stdDeviation="3.531"></feGaussianBlur></filter>
      <filter color-interpolation-filters="sRGB" filterUnits="userSpaceOnUse" height="24.054" id="ag-tb-f8" width="25.094" x="10.485" y=".58"><feFlood flood-opacity="0" result="BackgroundImageFix"></feFlood><feBlend in="SourceGraphic" in2="BackgroundImageFix" result="shape"></feBlend><feGaussianBlur stdDeviation="3.159"></feGaussianBlur></filter>
      <filter color-interpolation-filters="sRGB" filterUnits="userSpaceOnUse" height="30.007" id="ag-tb-f9" width="33.508" x="5.833" y="-12.467"><feFlood flood-opacity="0" result="BackgroundImageFix"></feFlood><feBlend in="SourceGraphic" in2="BackgroundImageFix" result="shape"></feBlend><feGaussianBlur stdDeviation="2.669"></feGaussianBlur></filter>
      <filter color-interpolation-filters="sRGB" filterUnits="userSpaceOnUse" height="26.151" id="ag-tb-f10" width="22.194" x="-8.355" y="-8.876"><feFlood flood-opacity="0" result="BackgroundImageFix"></feFlood><feBlend in="SourceGraphic" in2="BackgroundImageFix" result="shape"></feBlend><feGaussianBlur stdDeviation="3.303"></feGaussianBlur></filter>
    </defs>
  </svg>`;

  const AG_MONO_SVG = `<svg class="ag-svg ag-svg-mono" fill="currentColor" fill-rule="evenodd" viewBox="0 0 24 24" xmlns="http://www.w3.org/2000/svg">
    <path d="M21.751 22.607c1.34 1.005 3.35.335 1.508-1.508C17.73 15.74 18.904 1 12.037 1 5.17 1 6.342 15.74.815 21.1c-2.01 2.009.167 2.511 1.507 1.506 5.192-3.517 4.857-9.714 9.715-9.714 4.857 0 4.522 6.197 9.714 9.715z"></path>
  </svg>`;

  const FALLBACK_APP_SVG = `<svg width="13" height="13" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round">
    <rect x="3" y="3" width="18" height="18" rx="4" />
    <path d="M8 12h8" />
    <path d="M12 8v8" />
  </svg>`;

  let currentSettings = null;
  let renderedSettings = null;
  let currentViewMode = "pc";
  let systemTheme = "dark";
  let modalOpen = false;
  let openMenuKind = "";
  let compactRaf = null;
  let lastAppsRenderKey = "";

  function resolveEffectiveTheme(themeMode) {
    if (themeMode === "light" || themeMode === "dark") return themeMode;
    return systemTheme === "light" ? "light" : "dark";
  }

  function hexToRgba(hex, alpha) {
    const clean = (hex || "#1b1f4a").replace("#", "");
    if (clean.length !== 6) return `rgba(27, 31, 74, ${alpha})`;
    const r = parseInt(clean.slice(0, 2), 16);
    const g = parseInt(clean.slice(2, 4), 16);
    const b = parseInt(clean.slice(4, 6), 16);
    return `rgba(${r}, ${g}, ${b}, ${alpha.toFixed(3)})`;
  }

  function isHexLight(hex) {
    const clean = (hex || "").replace("#", "");
    if (clean.length !== 6) return false;
    const r = parseInt(clean.slice(0, 2), 16);
    const g = parseInt(clean.slice(2, 4), 16);
    const b = parseInt(clean.slice(4, 6), 16);
    return (0.299 * r + 0.587 * g + 0.114 * b) / 255 > 0.58;
  }

  function buildZenGradientCss(gradient) {
    const dots = (gradient && gradient.dots && gradient.dots.length)
      ? gradient.dots
      : [{ x: 0.52, y: 0.24, color: "#1b1f4a" }];
    const alpha = Math.max(0.2, Math.min(1, Number(gradient?.contrast ?? 0.85)));

    if (dots.length === 1) {
      const c = hexToRgba(dots[0].color, alpha);
      const cSoft = hexToRgba(dots[0].color, alpha * 0.68);
      return `radial-gradient(circle at ${Math.round(dots[0].x * 100)}% ${Math.round(dots[0].y * 100)}%, ${c} 0%, ${cSoft} 100%)`;
    }
    if (dots.length === 2) {
      const c0 = hexToRgba(dots[0].color, alpha);
      const c1 = hexToRgba(dots[1].color, alpha);
      const angle = Math.round(gradient?.angle ?? 135);
      return `linear-gradient(${angle}deg, ${c0} 0%, ${c1} 100%)`;
    }
    const radials = dots.slice(0, 3).map((d) => {
      const px = Math.round(d.x * 100);
      const py = Math.round(d.y * 100);
      return `radial-gradient(circle at ${px}% ${py}%, ${hexToRgba(d.color, alpha)} 0%, ${hexToRgba(d.color, 0)} 72%)`;
    });
    const base = `linear-gradient(${Math.round(gradient?.angle ?? 135)}deg, ${hexToRgba(dots[0].color, alpha * 0.92)}, ${hexToRgba(dots[1].color, alpha * 0.92)}, ${hexToRgba(dots[2].color, alpha * 0.92)})`;
    return `${radials.join(", ")}, ${base}`;
  }

  function normalizeToolbarItems(s) {
    const raw = s && Array.isArray(s.toolbar_items) ? s.toolbar_items : [];
    const out = [];
    for (const item of raw) {
      if (item && CANONICAL_TOOLBAR_IDS.includes(item.id) && !out.some((x) => x.id === item.id)) {
        out.push({ id: item.id, visible: item.visible !== false });
      }
    }
    for (const id of CANONICAL_TOOLBAR_IDS) {
      if (!out.some((x) => x.id === id)) {
        out.push({ id, visible: true });
      }
    }
    return out;
  }

  function getEnabledExternalApps(s) {
    const raw = s && Array.isArray(s.external_apps)
      ? s.external_apps
      : [{ id: "antigravity", name: "Antigravity", path: "", enabled: true, builtin: true, icon_data_url: null }];
    return raw.filter((a) => a && a.enabled !== false);
  }

  function getIconId(s) {
    const validIcons = ["color", "mono_light", "mono_dark", "tile_white"];
    return s && validIcons.includes(s.app_icon) ? s.app_icon : "color";
  }

  function setToolbarElVisible(el, visible) {
    if (!el) return;
    const isVisible = Boolean(visible);
    el.hidden = !isVisible;
    el.classList.toggle("tb-hidden", !isVisible);
    el.setAttribute("aria-hidden", String(!isVisible));
    el.style.display = isVisible ? "" : "none";
  }

  function getToolbarLayoutState(s) {
    const items = normalizeToolbarItems(s);
    const enabledApps = getEnabledExternalApps(s);
    const visibleMap = {};
    const hiddenItems = [];
    for (const item of items) {
      const explicitVisible = item.visible !== false;
      const canShowInBar =
        item.id === "apps" ? explicitVisible && enabledApps.length > 0 : explicitVisible;
      visibleMap[item.id] = canShowInBar;
      if (!explicitVisible) {
        hiddenItems.push(item);
      }
    }
    return {
      items,
      enabledApps,
      visibleMap,
      hiddenItems,
      hasOverflow: hiddenItems.length > 0,
    };
  }

  function renderExternalAppsExpanded(s, enabledApps) {
    if (!appsExpandedList) return;
    const iconId = getIconId(s);
    const renderKey =
      iconId +
      "|" +
      enabledApps
        .map((a) => `${a.id}:${a.name || ""}:${a.path || ""}:${a.icon_data_url ? a.icon_data_url.length : 0}`)
        .join(";");
    if (renderKey === lastAppsRenderKey) return;
    lastAppsRenderKey = renderKey;

    appsExpandedList.innerHTML = "";
    for (const app of enabledApps) {
      const btn = document.createElement("button");
      btn.type = "button";
      btn.className = "ext-app-pill-btn";
      btn.title = app.id === "antigravity" ? "Apri Antigravity" : `Apri ${app.name || "app"}`;
      btn.setAttribute("aria-label", btn.title);
      btn.setAttribute("data-app-icon", iconId);

      const iconWrap = document.createElement("span");
      iconWrap.className = "ag-icon-wrap";
      iconWrap.setAttribute("aria-hidden", "true");
      if (app.id === "antigravity") {
        iconWrap.innerHTML = AG_COLOR_SVG + AG_MONO_SVG;
      } else if (app.icon_data_url) {
        const img = document.createElement("img");
        img.src = app.icon_data_url;
        img.alt = "";
        img.draggable = false;
        img.className = "ext-app-img";
        iconWrap.appendChild(img);
      } else {
        iconWrap.classList.add("ext-app-fallback-icon");
        iconWrap.innerHTML = FALLBACK_APP_SVG;
      }

      const label = document.createElement("span");
      label.className = "ext-app-btn-label";
      label.textContent = app.name || "App";

      btn.appendChild(iconWrap);
      btn.appendChild(label);

      btn.addEventListener("mousedown", (e) => e.stopPropagation());
      btn.addEventListener("click", () => {
        invoke("launch_external_app", {
          id: app.id,
          path: app.path || null,
          name: app.name || null,
        }).catch(() => {});
      });

      appsExpandedList.appendChild(btn);
    }
  }

  function renderToolbar(s) {
    renderedSettings = s;
    const layout = getToolbarLayoutState(s);

    renderExternalAppsExpanded(s, layout.enabledApps);

    const nodeMap = {
      apps: toolbarItemApps,
      view_mode: viewModeToggle,
      perf: perfBtn,
      downloads: downloadsBtn,
      settings: settingsBtn,
    };

    if (toolbarActions) {
      layout.items.forEach((item, idx) => {
        const el = nodeMap[item.id];
        if (!el) return;
        // Reorder via CSS flex order so DOM nodes are never detached/reattached.
        el.style.order = String(idx);
        setToolbarElVisible(el, layout.visibleMap[item.id]);
      });
    }

    if (overflowMenuBtn) {
      setToolbarElVisible(overflowMenuBtn, layout.hasOverflow);
      if (!layout.hasOverflow && openMenuKind === "overflow") {
        invoke("toggle_toolbar_menu", { open: false }).catch(() => {});
      }
    }

    if (viewModeToggle) {
      viewModeToggle.setAttribute("data-labels-enabled", String(Boolean(s && s.show_view_mode_labels)));
    }

    // Run compaction synchronously so updates from Settings take effect right away.
    updateToolbarCompaction(layout);
  }

  function applyCompactionState(compactBrand, compactLabels, compactApps, layout) {
    if (appBrand) {
      appBrand.classList.toggle("compact-brand", compactBrand);
    }
    if (viewModeToggle) {
      const labelsEnabled = Boolean(renderedSettings && renderedSettings.show_view_mode_labels);
      viewModeToggle.setAttribute("data-show-labels", String(labelsEnabled && !compactLabels));
    }

    const activeLayout = layout || getToolbarLayoutState(renderedSettings);
    const appsItemVisible = Boolean(activeLayout.visibleMap.apps);
    const forceMenu = Boolean(renderedSettings && renderedSettings.apps_always_in_menu);
    const useMenu = forceMenu || compactApps;

    if (!appsItemVisible) {
      setToolbarElVisible(appsExpandedList, false);
      setToolbarElVisible(appsMenuBtn, false);
    } else {
      setToolbarElVisible(appsExpandedList, !useMenu);
      setToolbarElVisible(appsMenuBtn, useMenu);
    }
  }

  function fitsInTitlebar() {
    if (!titlebar || !appBrand || !windowControls) return true;
    const barW = titlebar.clientWidth;
    if (barW <= 0) return true;
    const brandW = appBrand.offsetWidth;
    const controlsW = windowControls.offsetWidth;
    return brandW + controlsW + MIN_DRAG_GAP <= barW;
  }

  function updateToolbarCompaction(layout) {
    if (!titlebar || !appBrand || !windowControls) return;
    const activeLayout = layout || getToolbarLayoutState(renderedSettings);
    const forceMenu = Boolean(renderedSettings && renderedSettings.apps_always_in_menu);
    const labelsEnabled = Boolean(renderedSettings && renderedSettings.show_view_mode_labels);

    // Level 0: all expanded (respecting apps_always_in_menu)
    applyCompactionState(false, false, forceMenu, activeLayout);
    if (fitsInTitlebar()) return;

    // Level 1: hide app name in brand (keep icon only)
    applyCompactionState(true, false, forceMenu, activeLayout);
    if (fitsInTitlebar()) return;

    // Level 2: hide Desktop/Mobile text labels inside view mode toggle
    if (labelsEnabled) {
      applyCompactionState(true, true, forceMenu, activeLayout);
      if (fitsInTitlebar()) return;
    }

    // Level 3: collapse external app shortcuts into single menu button
    applyCompactionState(true, true, true, activeLayout);
  }

  function scheduleCompaction() {
    if (compactRaf !== null) {
      cancelAnimationFrame(compactRaf);
    }
    compactRaf = requestAnimationFrame(() => {
      compactRaf = null;
      updateToolbarCompaction();
    });
  }

  function applyShellVisuals(s) {
    shellRoot.setAttribute("data-fancy", String(Boolean(s.fancy_style)));
    shellRoot.setAttribute("data-backdrop", s.backdrop_mode || "acrylic");

    let effectiveTheme = resolveEffectiveTheme(s.theme_mode);
    if (s.backdrop_mode === "gradient" && s.gradient) {
      const dots = s.gradient.dots || [];
      const lightCount = dots.filter((d) => isHexLight(d.color)).length;
      if (s.gradient.tone === "light" || (s.gradient.tone !== "dark" && lightCount > dots.length / 2)) {
        effectiveTheme = "light";
      } else {
        effectiveTheme = "dark";
      }
      shellRoot.style.setProperty("--zen-gradient", buildZenGradientCss(s.gradient));
      shellRoot.style.setProperty("--zen-grain", String(Number(s.gradient.grain ?? 0.18)));
    } else {
      shellRoot.style.removeProperty("--zen-gradient");
      shellRoot.style.removeProperty("--zen-grain");
    }

    shellRoot.setAttribute("data-theme", effectiveTheme);

    if (s.backdrop_mode === "flat") {
      const opacity = typeof s.flat_opacity === "number" ? Math.max(0, Math.min(1, s.flat_opacity)) : 1;
      shellRoot.style.setProperty("--flat-bg", hexToRgba(s.flat_hex_color || "#131314", opacity));
    } else {
      shellRoot.style.removeProperty("--flat-bg");
    }

    const iconId = getIconId(s);
    if (appBrandIcon) {
      const nextSrc = `icons/${iconId}.png`;
      if (appBrandIcon.getAttribute("src") !== nextSrc) {
        appBrandIcon.setAttribute("src", nextSrc);
      }
    }

    renderToolbar(s);
  }

  async function toggleMaximize() {
    try {
      const isMax = await invoke("win_toggle_maximize");
      shellRoot.setAttribute("data-maximized", String(Boolean(isMax)));
    } catch (e) {
      console.error("win_toggle_maximize error:", e);
    }
  }

  function updateDownloadsButton(summary) {
    if (!downloadsBtn || !dlRingFill) return;
    const active = summary && summary.active_count > 0;
    downloadsBtn.classList.toggle("downloading", Boolean(active));
    if (!active) {
      downloadsBtn.classList.remove("indeterminate");
      dlRingFill.style.strokeDasharray = `${DL_RING_CIRCUMFERENCE}`;
      dlRingFill.style.strokeDashoffset = `${DL_RING_CIRCUMFERENCE}`;
      return;
    }
    if (typeof summary.aggregate_progress === "number") {
      downloadsBtn.classList.remove("indeterminate");
      const ratio = Math.max(0, Math.min(1, summary.aggregate_progress));
      dlRingFill.style.strokeDasharray = `${DL_RING_CIRCUMFERENCE}`;
      dlRingFill.style.strokeDashoffset = `${DL_RING_CIRCUMFERENCE * (1 - ratio)}`;
    } else {
      downloadsBtn.classList.add("indeterminate");
      dlRingFill.style.strokeDasharray = `${DL_RING_CIRCUMFERENCE * 0.28} ${DL_RING_CIRCUMFERENCE * 0.72}`;
      dlRingFill.style.strokeDashoffset = "0";
    }
  }

  function triggerDownloadCompletePulse() {
    if (!downloadsBtn) return;
    downloadsBtn.classList.remove("pulse-complete");
    void downloadsBtn.offsetWidth;
    downloadsBtn.classList.add("pulse-complete");
  }

  function updateViewModeUI(mode) {
    const isPhone = mode === "phone";
    currentViewMode = isPhone ? "phone" : "pc";
    if (viewModeToggle) {
      viewModeToggle.setAttribute("data-mode", currentViewMode);
    }
    if (viewModePcBtn) {
      viewModePcBtn.classList.toggle("active", !isPhone);
      viewModePcBtn.setAttribute("aria-pressed", String(!isPhone));
    }
    if (viewModePhoneBtn) {
      viewModePhoneBtn.classList.toggle("active", isPhone);
      viewModePhoneBtn.setAttribute("aria-pressed", String(isPhone));
    }
  }

  function openToolbarMenuForButton(kind, btn) {
    if (!btn) return;
    const rect = btn.getBoundingClientRect();
    const anchorX = Math.round(rect.right);
    invoke("toggle_toolbar_menu", { kind, anchorX }).catch(() => {});
  }

  if (appsMenuBtn) {
    appsMenuBtn.addEventListener("mousedown", (e) => e.stopPropagation());
    appsMenuBtn.addEventListener("click", () => openToolbarMenuForButton("apps", appsMenuBtn));
  }

  if (overflowMenuBtn) {
    overflowMenuBtn.addEventListener("mousedown", (e) => e.stopPropagation());
    overflowMenuBtn.addEventListener("click", () => openToolbarMenuForButton("overflow", overflowMenuBtn));
  }

  if (viewModeToggle) {
    viewModeToggle.addEventListener("mousedown", (e) => e.stopPropagation());
  }
  if (viewModePcBtn) {
    viewModePcBtn.addEventListener("click", () => {
      updateViewModeUI("pc");
      invoke("set_view_mode", { mode: "pc" }).catch(() => {});
    });
  }
  if (viewModePhoneBtn) {
    viewModePhoneBtn.addEventListener("click", () => {
      updateViewModeUI("phone");
      invoke("set_view_mode", { mode: "phone" }).catch(() => {});
    });
  }

  if (perfBtn) {
    perfBtn.addEventListener("mousedown", (e) => e.stopPropagation());
    perfBtn.addEventListener("click", () => openToolbarMenuForButton("perf", perfBtn));
  }

  if (downloadsBtn) {
    downloadsBtn.addEventListener("mousedown", (e) => e.stopPropagation());
    downloadsBtn.addEventListener("click", () => {
      invoke("toggle_downloads_popover", {}).catch(() => {});
    });
    downloadsBtn.addEventListener("animationend", (e) => {
      if (e.animationName === "dl-complete-pulse") {
        downloadsBtn.classList.remove("pulse-complete");
      }
    });
  }

  if (settingsBtn) {
    settingsBtn.addEventListener("mousedown", (e) => e.stopPropagation());
    settingsBtn.addEventListener("click", () => {
      if (modalOpen) {
        invoke("request_close_settings").catch(() => {});
      } else {
        invoke("set_preview_open", { open: true }).catch(() => {});
      }
    });
  }

  if (dragRegion) {
    dragRegion.addEventListener("mousedown", (e) => {
      if (e.button === 0 && e.detail === 1) {
        invoke("win_start_drag").catch(() => {});
      }
    });
    dragRegion.addEventListener("dblclick", () => {
      toggleMaximize();
    });
  }

  if (pinBadge) {
    pinBadge.addEventListener("mousedown", (e) => e.stopPropagation());
    pinBadge.addEventListener("click", (e) => {
      e.stopPropagation();
      invoke("win_toggle_always_on_top").catch(() => {});
    });
  }

  window.addEventListener("keydown", (e) => {
    if (e.ctrlKey && e.shiftKey && !e.altKey && (e.code === "KeyP" || e.key.toLowerCase() === "p")) {
      e.preventDefault();
      invoke("win_toggle_always_on_top").catch(() => {});
      return;
    }
    if (e.shiftKey && !e.ctrlKey && !e.altKey && e.key === "Escape" && !modalOpen) {
      e.preventDefault();
      invoke("win_hide_to_tray").catch(() => {});
    }
  });

  minBtn.addEventListener("click", () => invoke("win_minimize"));
  maxBtn.addEventListener("click", () => toggleMaximize());
  closeBtn.addEventListener("click", () => invoke("win_close"));

  document.querySelectorAll(".resize-handle").forEach((handle) => {
    handle.addEventListener("mousedown", (e) => {
      if (e.button !== 0) return;
      const dir = handle.dataset.dir;
      if (dir) appWin.startResizeDragging(dir);
    });
  });

  if (typeof ResizeObserver !== "undefined" && titlebar) {
    const ro = new ResizeObserver(() => scheduleCompaction());
    ro.observe(titlebar);
  }
  window.addEventListener("resize", () => scheduleCompaction());

  async function init() {
    try {
      const isMax = await invoke("win_is_maximized");
      shellRoot.setAttribute("data-maximized", String(Boolean(isMax)));
      const viewMode = await invoke("get_view_mode");
      updateViewModeUI(viewMode);
      const isPinned = await invoke("win_is_always_on_top");
      if (pinBadge) pinBadge.hidden = !isPinned;
      systemTheme = await invoke("get_system_theme");
      currentSettings = await invoke("get_settings");
      applyShellVisuals(currentSettings);
      const dlSummary = await invoke("get_downloads");
      updateDownloadsButton(dlSummary);
    } catch (e) {
      console.error("Init error:", e);
    }

    listen("system-theme-changed", (event) => {
      systemTheme = event.payload || "dark";
      if (currentSettings) applyShellVisuals(currentSettings);
    });

    listen("settings-updated", (event) => {
      if (!event.payload) return;
      currentSettings = event.payload;
      applyShellVisuals(currentSettings);
    });

    listen("settings-preview", (event) => {
      if (!event.payload) return;
      applyShellVisuals(event.payload);
    });

    listen("window-maximized", (event) => {
      shellRoot.setAttribute("data-maximized", String(Boolean(event.payload)));
      scheduleCompaction();
    });

    listen("view-mode-changed", (event) => {
      updateViewModeUI(event.payload || "pc");
    });

    listen("window-pinned", (event) => {
      if (pinBadge) pinBadge.hidden = !Boolean(event.payload);
      scheduleCompaction();
    });

    listen("modal-state-changed", (event) => {
      modalOpen = Boolean(event.payload);
      settingsBtn.classList.toggle("active", modalOpen);
    });

    listen("downloads-updated", (event) => {
      updateDownloadsButton(event.payload);
    });

    listen("download-completed", () => {
      triggerDownloadCompletePulse();
    });

    listen("downloads-popover-changed", (event) => {
      if (downloadsBtn) {
        downloadsBtn.classList.toggle("active", Boolean(event.payload));
      }
    });

    listen("toolbar-menu-changed", (event) => {
      const payload = event.payload || {};
      openMenuKind = payload.kind || "";
      if (appsMenuBtn) appsMenuBtn.classList.toggle("active", openMenuKind === "apps");
      if (perfBtn) perfBtn.classList.toggle("active", openMenuKind === "perf");
      if (overflowMenuBtn) overflowMenuBtn.classList.toggle("active", openMenuKind === "overflow");
    });
  }

  init();
})();
