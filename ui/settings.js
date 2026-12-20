(function () {
  const { invoke } = window.__TAURI__.core;
  const { listen } = window.__TAURI__.event;

  const shellRoot = document.getElementById("shell-root");
  const settingsOverlay = document.getElementById("settings-overlay");
  const settingsSidebar = document.getElementById("settings-sidebar");
  const sidebarToggleBtn = document.getElementById("sidebar-toggle-btn");
  const closeSettingsBtn = document.getElementById("close-settings-btn");
  const tabHeading = document.getElementById("tab-heading");
  const navItems = document.querySelectorAll(".nav-item");
  const tabPanels = document.querySelectorAll(".tab-panel");

  const unsavedBar = document.getElementById("unsaved-bar");
  const discardBtn = document.getElementById("discard-settings-btn");
  const saveBtn = document.getElementById("save-settings-btn");

  let savedSettings = null;
  let draftSettings = null;
  let systemTheme = "dark";
  let selectedDotIdx = 0;
  let isRecordingShortcut = false;

  // --- Controls ---
  const elAutostart = document.getElementById("set-autostart");
  const elHideOnClose = document.getElementById("set-hide-on-close");
  const elAutoCheckUpdates = document.getElementById("set-auto-check-updates");
  const elShowViewModeLabels = document.getElementById("set-show-view-mode-labels");
  const elAppsAlwaysInMenu = document.getElementById("set-apps-always-in-menu");
  const elToolbarItemsList = document.getElementById("toolbar-items-list");
  const elExternalAppsList = document.getElementById("external-apps-list");
  const btnAddExternalApp = document.getElementById("btn-add-external-app");
  const elDisableFullscreen = document.getElementById("set-disable-fullscreen");
  const rowCustomShortcut = document.getElementById("row-custom-shortcut");
  const shortcutRecorderBtn = document.getElementById("shortcut-recorder");
  const shortcutKeysDisplay = document.getElementById("shortcut-keys-display");

  const elFancyStyle = document.getElementById("set-fancy-style");
  const appIconPicker = document.getElementById("app-icon-picker");
  const infoBrandIcon = document.getElementById("info-brand-icon");
  const rowFlatHex = document.getElementById("row-flat-hex");
  const rowFlatOpacity = document.getElementById("row-flat-opacity");
  const elFlatTrigger = document.getElementById("flat-color-trigger");
  const elFlatSwatchFill = document.getElementById("flat-color-swatch-fill");
  const elFlatText = document.getElementById("set-flat-color-text");
  const elFlatOpacity = document.getElementById("set-flat-opacity");
  const elFlatOpacityVal = document.getElementById("flat-opacity-val");

  // --- Zen Gradient Controls ---
  const zenPanel = document.getElementById("zen-gradient-panel");
  const zenHarmonyLabel = document.getElementById("zen-harmony-label");
  const zenLivePreview = document.getElementById("zen-live-preview");
  const zenWheel = document.getElementById("zen-wheel");
  const zenDotsLayer = document.getElementById("zen-dots-layer");
  const zenDotsList = document.getElementById("zen-dots-list");
  const zenToneBtns = document.querySelectorAll(".zen-tone-bar .zen-icon-btn");
  const zenAddDotBtn = document.getElementById("zen-add-dot");
  const zenRemoveDotBtn = document.getElementById("zen-remove-dot");
  const zenHarmonyBtn = document.getElementById("zen-harmony-btn");
  const zenHarmonyPills = document.querySelectorAll(".zen-pill");
  const zenPresets = document.querySelectorAll(".zen-preset");
  const zenContrastSlider = document.getElementById("zen-contrast-slider");
  const zenContrastThumb = document.getElementById("zen-contrast-thumb");
  const zenContrastVal = document.getElementById("zen-contrast-val");
  const zenGrainDial = document.getElementById("zen-grain-dial");
  const zenDialKnob = document.getElementById("zen-dial-knob");
  const zenGrainVal = document.getElementById("zen-grain-val");
  const zenAngleRange = document.getElementById("zen-angle-range");
  const zenAngleVal = document.getElementById("zen-angle-val");

  // --- Audio, Download & Privacy ---
  const rowDownloadPath = document.getElementById("row-download-path");
  const descDownloadPath = document.getElementById("desc-download-path");
  const elDownloadPath = document.getElementById("set-download-path");
  const btnBrowseDownload = document.getElementById("btn-browse-download");
  let defaultDownloadDir = "";

  const PERMISSION_OPTIONS = [
    { value: "ask", label: "Chiedi" },
    { value: "allow", label: "Consenti" },
    { value: "deny", label: "Nega" },
  ];

  function normalizePermValue(val) {
    if (val === "allow" || val === "deny") return val;
    return "ask";
  }

  let lastAudioCache = { inputs: [], outputs: [] };

  const checkUpdatesBtn = document.getElementById("check-updates-btn");
  const testNotificationBtn = document.getElementById("test-notification-btn");
  const devTestNotifDesc = document.getElementById("dev-test-notif-desc");
  const updateStatusMsg = document.getElementById("update-status-msg");

  // --- Sviluppatore Controls ---
  const devLifecycleBadge = document.getElementById("dev-lifecycle-badge");
  const devLifecycleText = document.getElementById("dev-lifecycle-text");
  const devStatusDesc = document.getElementById("dev-status-desc");
  const btnForceFreeze = document.getElementById("btn-force-freeze");
  const elTrayAlwaysActive = document.getElementById("set-tray-always-active");
  const rowDeepFreezeTime = document.getElementById("row-deep-freeze-time");
  const elDeepFreezeVal = document.getElementById("set-deep-freeze-val");
  const deepFreezeUnitToggle = document.getElementById("deep-freeze-unit-toggle");
  const elAggressiveRamTrim = document.getElementById("set-aggressive-ram-trim");
  const elRespectDownloads = document.getElementById("set-respect-downloads");
  const elTrayNetworkEnabled = document.getElementById("set-tray-network-enabled");
  const rowNetBlockTime = document.getElementById("row-net-block-time");
  const descNetBlockTime = document.getElementById("desc-net-block-time");
  const elNetBlockVal = document.getElementById("set-net-block-val");
  const netBlockUnitToggle = document.getElementById("net-block-unit-toggle");
  const elDevtoolsEnabled = document.getElementById("set-devtools-enabled");
  const elDebugLogging = document.getElementById("set-debug-logging");
  const elNotifDlCompletedSecs = document.getElementById("set-notif-dl-completed-secs");
  const elNotifDlErrorSecs = document.getElementById("set-notif-dl-error-secs");
  const elNotifInfoSecs = document.getElementById("set-notif-info-secs");
  const elNotifUpdateSecs = document.getElementById("set-notif-update-secs");
  const rowUpdateCheckDelay = document.getElementById("row-update-check-delay");
  const elUpdateCheckDelaySecs = document.getElementById("set-update-check-delay-secs");
  let freezeUnit = "m";
  let netBlockUnit = "m";

  // --- CustomSelect Component ---
  const allCustomSelects = [];
  let openCustomSelect = null;

  class CustomSelect {
    constructor(mountEl, options, onChange) {
      this.mountEl = mountEl;
      this.options = options || [];
      this.onChange = onChange;
      this.value = "";
      this.isOpen = false;
      this.focusedIdx = -1;

      this.root = document.createElement("div");
      this.root.className = "custom-select";

      this.trigger = document.createElement("button");
      this.trigger.type = "button";
      this.trigger.className = "custom-select-trigger";
      this.trigger.setAttribute("aria-haspopup", "listbox");
      this.trigger.setAttribute("aria-expanded", "false");

      this.labelSpan = document.createElement("span");
      this.labelSpan.className = "custom-select-label";

      this.chevron = document.createElementNS("http://www.w3.org/2000/svg", "svg");
      this.chevron.setAttribute("width", "12");
      this.chevron.setAttribute("height", "12");
      this.chevron.setAttribute("viewBox", "0 0 12 12");
      this.chevron.setAttribute("fill", "none");
      this.chevron.setAttribute("class", "custom-select-chevron");
      this.chevron.innerHTML =
        '<path d="M2.5 4.5L6 8L9.5 4.5" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"/>';

      this.trigger.appendChild(this.labelSpan);
      this.trigger.appendChild(this.chevron);

      this.menu = document.createElement("div");
      this.menu.className = "custom-select-menu";
      this.menu.setAttribute("role", "listbox");
      this.menu.hidden = true;

      this.root.appendChild(this.trigger);
      this.mountEl.innerHTML = "";
      this.mountEl.appendChild(this.root);
      document.body.appendChild(this.menu);

      this.trigger.addEventListener("click", (e) => {
        e.stopPropagation();
        if (this.isOpen) {
          this.close();
        } else {
          this.open();
        }
      });

      this.trigger.addEventListener("keydown", (e) => {
        if (e.key === "ArrowDown" || e.key === "ArrowUp") {
          e.preventDefault();
          if (!this.isOpen) this.open();
          else this.moveFocus(e.key === "ArrowDown" ? 1 : -1);
        } else if (e.key === "Enter" || e.key === " ") {
          if (this.isOpen && this.focusedIdx >= 0) {
            e.preventDefault();
            const opt = this.options[this.focusedIdx];
            if (opt) this.selectOption(opt.value);
          }
        }
      });

      this.renderOptions();
      allCustomSelects.push(this);
    }

    setOptions(options) {
      this.options = options || [];
      this.renderOptions();
      this.updateLabel();
    }

    setValue(val) {
      this.value = val != null ? String(val) : "";
      this.updateLabel();
      this.syncOptionStates();
    }

    getValue() {
      return this.value;
    }

    updateLabel() {
      const found = this.options.find((o) => o.value === this.value);
      this.labelSpan.textContent = found ? found.label : (this.options[0]?.label || "");
    }

    syncOptionStates() {
      const items = this.menu.querySelectorAll(".custom-select-option");
      items.forEach((el, idx) => {
        const isSel = el.dataset.value === this.value;
        el.classList.toggle("selected", isSel);
        el.classList.toggle("focused", idx === this.focusedIdx);
        el.setAttribute("aria-selected", String(isSel));
      });
    }

    renderOptions() {
      this.menu.innerHTML = "";
      this.options.forEach((opt, idx) => {
        const btn = document.createElement("button");
        btn.type = "button";
        btn.className = "custom-select-option";
        btn.dataset.value = opt.value;
        btn.setAttribute("role", "option");

        const textSpan = document.createElement("span");
        textSpan.textContent = opt.label;
        btn.appendChild(textSpan);

        const check = document.createElement("span");
        check.className = "custom-select-check";
        check.textContent = "✓";
        btn.appendChild(check);

        btn.addEventListener("click", (e) => {
          e.stopPropagation();
          this.selectOption(opt.value);
        });
        btn.addEventListener("mouseenter", () => {
          this.focusedIdx = idx;
          this.syncOptionStates();
        });

        this.menu.appendChild(btn);
      });
      this.syncOptionStates();
    }

    selectOption(val) {
      const changed = this.value !== val;
      this.value = val;
      this.updateLabel();
      this.syncOptionStates();
      this.close();
      if (changed && this.onChange) {
        this.onChange(val);
      } else if (!changed && val === "__custom__" && this.onChange) {
        this.onChange(val);
      }
    }

    moveFocus(delta) {
      if (!this.options.length) return;
      this.focusedIdx = (this.focusedIdx + delta + this.options.length) % this.options.length;
      this.syncOptionStates();
    }

    open() {
      allCustomSelects.forEach((s) => {
        if (s !== this) s.close();
      });
      this.isOpen = true;
      openCustomSelect = this;
      this.root.classList.add("open");
      this.trigger.setAttribute("aria-expanded", "true");
      this.focusedIdx = Math.max(0, this.options.findIndex((o) => o.value === this.value));
      this.syncOptionStates();

      this.menu.hidden = false;
      const rect = this.trigger.getBoundingClientRect();
      const menuWidth = Math.max(rect.width, 185);
      this.menu.style.minWidth = `${menuWidth}px`;
      this.menu.style.left = `${Math.min(rect.left, window.innerWidth - menuWidth - 12)}px`;

      const menuH = Math.min(this.menu.scrollHeight || 220, 240);
      const spaceBelow = window.innerHeight - rect.bottom - 12;
      if (spaceBelow < menuH && rect.top > menuH + 12) {
        this.menu.style.top = "auto";
        this.menu.style.bottom = `${window.innerHeight - rect.top + 6}px`;
        this.menu.classList.add("flip-up");
      } else {
        this.menu.style.bottom = "auto";
        this.menu.style.top = `${rect.bottom + 6}px`;
        this.menu.classList.remove("flip-up");
      }
    }

    close() {
      if (!this.isOpen) return;
      this.isOpen = false;
      if (openCustomSelect === this) openCustomSelect = null;
      this.root.classList.remove("open");
      this.trigger.setAttribute("aria-expanded", "false");
      this.menu.hidden = true;
    }
  }

  document.addEventListener("click", () => {
    if (openCustomSelect) openCustomSelect.close();
    closeFlatColorPicker();
  });

  // --- Instantiate Custom Selects ---
  const SHORTCUT_PRESETS = [
    { value: "Alt+G", label: "Alt + G" },
    { value: "Alt+Shift+G", label: "Alt + Maiusc + G" },
    { value: "Alt+Space", label: "Alt + Barra spaziatrice" },
    { value: "Alt+Shift+Space", label: "Alt + Maiusc + Barra spaz." },
    { value: "Super+Alt+Space", label: "Win + Alt + Barra spaziatrice" },
    { value: "Super+Shift+G", label: "Win + Maiusc + G" },
    { value: "", label: "Nessuna" },
    { value: "__custom__", label: "Personalizzata" },
  ];

  const csGlobalShortcut = new CustomSelect(
    document.getElementById("select-global-shortcut"),
    SHORTCUT_PRESETS,
    (val) => {
      if (!draftSettings) return;
      if (val === "__custom__") {
        rowCustomShortcut.hidden = false;
        renderShortcutDisplay(draftSettings.global_shortcut || "Ctrl+Alt+G");
        startShortcutRecording();
      } else {
        stopShortcutRecording();
        rowCustomShortcut.hidden = true;
        draftSettings.global_shortcut = val;
        markChanged();
      }
    }
  );

  function formatSecondsReadable(secs) {
    const s = Math.max(0, Math.round(Number(secs) || 0));
    if (s === 0) return "0 s";
    if (s % 60 === 0) return `${s / 60} min`;
    return `${s} s`;
  }

  function updateUnitToggleUI(toggleEl, unit) {
    if (!toggleEl) return;
    toggleEl.querySelectorAll(".dev-unit-btn").forEach((btn) => {
      btn.classList.toggle("active", btn.dataset.unit === unit);
    });
  }

  function syncDeveloperUI(s) {
    if (!s) return;
    const alwaysActive = Boolean(s.tray_always_active);
    const netEnabled = Boolean(s.tray_network_enabled);
    const freezeSecs = Math.max(0, parseInt(s.deep_freeze_seconds ?? 180, 10) || 0);
    let netSecs = Math.max(0, parseInt(s.tray_network_block_seconds ?? 60, 10) || 0);
    if (!alwaysActive && netSecs > freezeSecs) {
      netSecs = freezeSecs;
      s.tray_network_block_seconds = netSecs;
    }

    if (elTrayAlwaysActive) elTrayAlwaysActive.checked = alwaysActive;
    if (elAggressiveRamTrim) elAggressiveRamTrim.checked = s.aggressive_ram_trim !== false;
    if (elRespectDownloads) elRespectDownloads.checked = s.respect_active_downloads !== false;
    if (elTrayNetworkEnabled) elTrayNetworkEnabled.checked = netEnabled;
    if (elDevtoolsEnabled) elDevtoolsEnabled.checked = Boolean(s.devtools_enabled);
    if (elDebugLogging) elDebugLogging.checked = Boolean(s.debug_logging);
    if (elNotifDlCompletedSecs) {
      elNotifDlCompletedSecs.value = String(Math.max(0, Math.min(120, parseInt(s.notif_download_completed_secs ?? 4, 10) || 0)));
    }
    if (elNotifDlErrorSecs) {
      elNotifDlErrorSecs.value = String(Math.max(0, Math.min(120, parseInt(s.notif_download_error_secs ?? 4, 10) || 0)));
    }
    if (elNotifInfoSecs) {
      elNotifInfoSecs.value = String(Math.max(0, Math.min(120, parseInt(s.notif_info_secs ?? 5, 10) || 0)));
    }
    if (elNotifUpdateSecs) {
      elNotifUpdateSecs.value = String(Math.max(0, Math.min(120, parseInt(s.notif_update_secs ?? 7, 10) || 0)));
    }
    const autoCheckOn = s.auto_check_updates !== false;
    if (rowUpdateCheckDelay) rowUpdateCheckDelay.classList.toggle("is-disabled", !autoCheckOn);
    if (elUpdateCheckDelaySecs) {
      elUpdateCheckDelaySecs.disabled = !autoCheckOn;
      elUpdateCheckDelaySecs.value = String(Math.max(0, Math.min(300, parseInt(s.update_check_delay_secs ?? 10, 10) || 0)));
    }

    if (rowDeepFreezeTime) rowDeepFreezeTime.classList.toggle("is-disabled", alwaysActive);
    if (elDeepFreezeVal) {
      elDeepFreezeVal.disabled = alwaysActive;
      elDeepFreezeVal.value = String(freezeUnit === "m" ? Math.round(freezeSecs / 60) : freezeSecs);
    }
    updateUnitToggleUI(deepFreezeUnitToggle, freezeUnit);

    const netDisabled = alwaysActive || netEnabled;
    if (rowNetBlockTime) rowNetBlockTime.classList.toggle("is-disabled", netDisabled);
    if (elNetBlockVal) {
      elNetBlockVal.disabled = netDisabled;
      elNetBlockVal.value = String(netBlockUnit === "m" ? Math.round(netSecs / 60) : netSecs);
    }
    updateUnitToggleUI(netBlockUnitToggle, netBlockUnit);

    if (descNetBlockTime) {
      descNetBlockTime.textContent = alwaysActive
        ? "Disabilitato perché l'app resta sempre attiva nel tray"
        : netEnabled
          ? "Disabilitato perché l'uso della rete nel tray è consentito"
          : `Vincolo attivo: massimo ${formatSecondsReadable(freezeSecs)} (≤ freeze profondo)`;
    }
  }

  function renderLifecycleStatus(status) {
    if (!status || !devLifecycleBadge || !devLifecycleText) return;
    const state = status.state || "active";
    devLifecycleBadge.className = `dev-status-badge is-${state}`;
    const labelMap = {
      active: "Attiva",
      suspended: "Sospesa",
      network_blocked: "Rete bloccata",
      deep_frozen: "Freeze profondo",
    };
    devLifecycleText.textContent = labelMap[state] || "Attiva";
    if (devStatusDesc) {
      const dlCount = Number(status.active_downloads) || 0;
      devStatusDesc.textContent =
        dlCount > 0
          ? `${dlCount} download attivi in corso`
          : state === "deep_frozen"
            ? "WebView2 scaricata — RAM ridotta al minimo"
            : state === "network_blocked"
              ? "Richieste di rete WebView2 bloccate nel tray"
              : state === "suspended"
                ? "WebView2 sospesa tramite TrySuspend"
                : "Processo nativo e WebView2 pienamente operativi";
    }
  }

  function refreshLifecycleStatus() {
    invoke("get_lifecycle_status").then(renderLifecycleStatus).catch(() => {});
  }

  if (btnForceFreeze) {
    btnForceFreeze.addEventListener("click", () => {
      invoke("force_deep_freeze_now").catch(() => {});
    });
  }

  if (elTrayAlwaysActive) {
    elTrayAlwaysActive.addEventListener("change", () => {
      if (!draftSettings) return;
      draftSettings.tray_always_active = elTrayAlwaysActive.checked;
      syncDeveloperUI(draftSettings);
      markChanged();
    });
  }

  if (elAggressiveRamTrim) {
    elAggressiveRamTrim.addEventListener("change", () => {
      if (!draftSettings) return;
      draftSettings.aggressive_ram_trim = elAggressiveRamTrim.checked;
      markChanged();
    });
  }

  if (elRespectDownloads) {
    elRespectDownloads.addEventListener("change", () => {
      if (!draftSettings) return;
      draftSettings.respect_active_downloads = elRespectDownloads.checked;
      markChanged();
    });
  }

  if (elTrayNetworkEnabled) {
    elTrayNetworkEnabled.addEventListener("change", () => {
      if (!draftSettings) return;
      draftSettings.tray_network_enabled = elTrayNetworkEnabled.checked;
      syncDeveloperUI(draftSettings);
      markChanged();
    });
  }

  if (elDevtoolsEnabled) {
    elDevtoolsEnabled.addEventListener("change", () => {
      if (!draftSettings) return;
      draftSettings.devtools_enabled = elDevtoolsEnabled.checked;
      markChanged();
    });
  }

  if (elDebugLogging) {
    elDebugLogging.addEventListener("change", () => {
      if (!draftSettings) return;
      draftSettings.debug_logging = elDebugLogging.checked;
      markChanged();
    });
  }

  function bindNotifSecsInput(el, fieldKey, maxVal = 120) {
    if (!el) return;
    const apply = (clampDisplay) => {
      if (!draftSettings) return;
      const raw = parseInt(el.value, 10);
      const val = Number.isFinite(raw) ? Math.max(0, Math.min(maxVal, raw)) : 0;
      draftSettings[fieldKey] = val;
      if (clampDisplay) el.value = String(val);
      markChanged();
    };
    el.addEventListener("input", () => apply(false));
    el.addEventListener("change", () => apply(true));
  }

  bindNotifSecsInput(elNotifDlCompletedSecs, "notif_download_completed_secs");
  bindNotifSecsInput(elNotifDlErrorSecs, "notif_download_error_secs");
  bindNotifSecsInput(elNotifInfoSecs, "notif_info_secs");
  bindNotifSecsInput(elNotifUpdateSecs, "notif_update_secs");
  bindNotifSecsInput(elUpdateCheckDelaySecs, "update_check_delay_secs", 300);

  if (deepFreezeUnitToggle) {
    deepFreezeUnitToggle.querySelectorAll(".dev-unit-btn").forEach((btn) => {
      btn.addEventListener("click", () => {
        if (!draftSettings || draftSettings.tray_always_active) return;
        freezeUnit = btn.dataset.unit === "s" ? "s" : "m";
        syncDeveloperUI(draftSettings);
      });
    });
  }

  if (netBlockUnitToggle) {
    netBlockUnitToggle.querySelectorAll(".dev-unit-btn").forEach((btn) => {
      btn.addEventListener("click", () => {
        if (!draftSettings || draftSettings.tray_always_active || draftSettings.tray_network_enabled) return;
        netBlockUnit = btn.dataset.unit === "s" ? "s" : "m";
        syncDeveloperUI(draftSettings);
      });
    });
  }

  if (elDeepFreezeVal) {
    elDeepFreezeVal.addEventListener("input", () => {
      if (!draftSettings) return;
      const raw = Math.max(0, parseInt(elDeepFreezeVal.value, 10) || 0);
      const secs = freezeUnit === "m" ? raw * 60 : raw;
      draftSettings.deep_freeze_seconds = secs;
      draftSettings.deep_freeze_minutes = secs === 0 ? 0 : Math.ceil(secs / 60);
      if (!draftSettings.tray_always_active && (draftSettings.tray_network_block_seconds || 0) > secs) {
        draftSettings.tray_network_block_seconds = secs;
      }
      if (descNetBlockTime && !draftSettings.tray_always_active && !draftSettings.tray_network_enabled) {
        descNetBlockTime.textContent = `Vincolo attivo: massimo ${formatSecondsReadable(secs)} (≤ freeze profondo)`;
      }
      if (elNetBlockVal && !elNetBlockVal.disabled) {
        const netSecs = Math.max(0, draftSettings.tray_network_block_seconds || 0);
        elNetBlockVal.value = String(netBlockUnit === "m" ? Math.round(netSecs / 60) : netSecs);
      }
      markChanged();
    });
  }

  if (elNetBlockVal) {
    elNetBlockVal.addEventListener("input", () => {
      if (!draftSettings) return;
      const raw = Math.max(0, parseInt(elNetBlockVal.value, 10) || 0);
      let secs = netBlockUnit === "m" ? raw * 60 : raw;
      const maxSecs = Math.max(0, parseInt(draftSettings.deep_freeze_seconds ?? 180, 10) || 0);
      if (!draftSettings.tray_always_active && secs > maxSecs) {
        secs = maxSecs;
        elNetBlockVal.value = String(netBlockUnit === "m" ? Math.round(secs / 60) : secs);
      }
      draftSettings.tray_network_block_seconds = secs;
      markChanged();
    });
  }

  const csThemeMode = new CustomSelect(
    document.getElementById("select-theme-mode"),
    [
      { value: "system", label: "Sistema" },
      { value: "dark", label: "Scuro" },
      { value: "light", label: "Chiaro" },
    ],
    (val) => {
      if (!draftSettings) return;
      draftSettings.theme_mode = val;
      if (draftSettings.gradient && draftSettings.gradient.tone === "auto") {
        syncSecondaryDotsFromPrimary();
        renderZenPanel();
      }
      markChanged({ visual: true });
    }
  );

  const csBackdropMode = new CustomSelect(
    document.getElementById("select-backdrop-mode"),
    [
      { value: "none", label: "Nessuno" },
      { value: "acrylic", label: "Acrylic" },
      { value: "mica", label: "Mica" },
      { value: "mica_alt", label: "Mica Alt" },
      { value: "frosted", label: "Frosted Glass" },
      { value: "glass", label: "Glass" },
      { value: "flat", label: "Colore Piatto (HEX)" },
      { value: "gradient", label: "Sfumato (Zen)" },
    ],
    (val) => {
      if (!draftSettings) return;
      draftSettings.backdrop_mode = val;
      const isFlat = val === "flat";
      rowFlatHex.hidden = !isFlat;
      if (rowFlatOpacity) rowFlatOpacity.hidden = !isFlat;
      if (!isFlat) closeFlatColorPicker();
      zenPanel.hidden = val !== "gradient";
      if (val === "gradient") {
        renderZenPanel();
      }
      markChanged({ visual: true });
    }
  );

  const csAudioInput = new CustomSelect(
    document.getElementById("select-audio-input"),
    [{ value: "", label: "Predefinito di sistema" }],
    (val) => {
      if (!draftSettings) return;
      draftSettings.audio_input_id = val;
      if (!val) {
        draftSettings.audio_input_label = "";
      } else {
        const found = (lastAudioCache.inputs || []).find((d) => d.id === val);
        if (found) draftSettings.audio_input_label = found.label;
      }
      markChanged();
    }
  );

  const csAudioOutput = new CustomSelect(
    document.getElementById("select-audio-output"),
    [{ value: "", label: "Predefinito di sistema" }],
    (val) => {
      if (!draftSettings) return;
      draftSettings.audio_output_id = val;
      if (!val) {
        draftSettings.audio_output_label = "";
      } else {
        const found = (lastAudioCache.outputs || []).find((d) => d.id === val);
        if (found) draftSettings.audio_output_label = found.label;
      }
      markChanged();
    }
  );

  const csPermMic = new CustomSelect(
    document.getElementById("select-perm-mic"),
    PERMISSION_OPTIONS,
    (val) => {
      if (!draftSettings) return;
      draftSettings.perm_microphone = normalizePermValue(val);
      markChanged();
    }
  );

  const csPermCam = new CustomSelect(
    document.getElementById("select-perm-cam"),
    PERMISSION_OPTIONS,
    (val) => {
      if (!draftSettings) return;
      draftSettings.perm_camera = normalizePermValue(val);
      markChanged();
    }
  );

  const csPermScreen = new CustomSelect(
    document.getElementById("select-perm-screen"),
    PERMISSION_OPTIONS,
    (val) => {
      if (!draftSettings) return;
      draftSettings.perm_screen = normalizePermValue(val);
      markChanged();
    }
  );

  const csPermClipboard = new CustomSelect(
    document.getElementById("select-perm-clipboard"),
    PERMISSION_OPTIONS,
    (val) => {
      if (!draftSettings) return;
      draftSettings.perm_clipboard = normalizePermValue(val);
      markChanged();
    }
  );

  const csPermNotif = new CustomSelect(
    document.getElementById("select-perm-notif"),
    PERMISSION_OPTIONS,
    (val) => {
      if (!draftSettings) return;
      draftSettings.perm_notifications = normalizePermValue(val);
      markChanged();
    }
  );

  const csDownloadMode = new CustomSelect(
    document.getElementById("select-download-mode"),
    [
      { value: "default", label: "Percorso di default" },
      { value: "custom", label: "Percorso personalizzato" },
      { value: "ask", label: "Chiedi ogni volta" },
    ],
    (val) => {
      if (!draftSettings) return;
      draftSettings.download_mode = val;
      if (val === "custom" && !draftSettings.download_path && defaultDownloadDir) {
        draftSettings.download_path = defaultDownloadDir;
      }
      syncDownloadPathUI();
      markChanged();
    }
  );

  // --- Helpers ---
  function deepClone(obj) {
    return JSON.parse(JSON.stringify(obj));
  }

  function isDirty() {
    if (!savedSettings || !draftSettings) return false;
    return JSON.stringify(savedSettings) !== JSON.stringify(draftSettings);
  }

  function resolveEffectiveTheme(themeMode) {
    if (themeMode === "light" || themeMode === "dark") return themeMode;
    return systemTheme === "light" ? "light" : "dark";
  }

  function applyTheme(s) {
    if (!s) return;
    shellRoot.setAttribute("data-theme", resolveEffectiveTheme(s.theme_mode));
  }

  function updateUnsavedBar() {
    const dirty = isDirty();
    unsavedBar.hidden = !dirty;
  }

  function triggerUnsavedAttention() {
    unsavedBar.hidden = false;
    unsavedBar.classList.remove("attention");
    void unsavedBar.offsetWidth;
    unsavedBar.classList.add("attention");
    setTimeout(() => unsavedBar.classList.remove("attention"), 650);
  }

  let previewTimer = null;
  function scheduleLivePreview() {
    if (!draftSettings) return;
    applyTheme(draftSettings);
    if (previewTimer) return;
    previewTimer = setTimeout(() => {
      previewTimer = null;
      if (!draftSettings) return;
      invoke("preview_settings", { previewSettings: draftSettings }).catch((e) =>
        console.error("preview_settings error:", e)
      );
    }, 24);
  }

  function markChanged(opts = {}) {
    updateUnsavedBar();
    if (opts.visual) {
      scheduleLivePreview();
    }
  }

  // --- Sidebar Collapse (manual + responsive auto-compact) ---
  const SIDEBAR_AUTO_COLLAPSE_WIDTH = 820;
  let userSidebarCollapsed = false;

  function applySidebarCollapseState() {
    const narrow = window.innerWidth < SIDEBAR_AUTO_COLLAPSE_WIDTH;
    settingsSidebar.classList.toggle("auto-collapsed", narrow);
    settingsSidebar.classList.toggle("collapsed", narrow || userSidebarCollapsed);
    sidebarToggleBtn.disabled = narrow;
    sidebarToggleBtn.title = narrow
      ? "Menu compattato automaticamente per lo spazio disponibile"
      : userSidebarCollapsed
        ? "Espandi menu"
        : "Comprimi menu";
  }

  function initSidebarState() {
    userSidebarCollapsed = localStorage.getItem("gemini_desktop_sidebar_collapsed") === "true";
    applySidebarCollapseState();
  }

  window.addEventListener("resize", () => {
    applySidebarCollapseState();
    if (openCustomSelect) {
      openCustomSelect.close();
    }
    closeFlatColorPicker();
  });

  sidebarToggleBtn.addEventListener("click", () => {
    if (window.innerWidth < SIDEBAR_AUTO_COLLAPSE_WIDTH) return;
    userSidebarCollapsed = !userSidebarCollapsed;
    localStorage.setItem("gemini_desktop_sidebar_collapsed", String(userSidebarCollapsed));
    applySidebarCollapseState();
  });

  // --- Shortcut Recorder ---
  const KEY_LABELS_IT = {
    Control: "Ctrl",
    Alt: "Alt",
    Shift: "Maiusc",
    Super: "Win",
    Meta: "Win",
    Space: "Barra spaziatrice",
    " ": "Barra spaziatrice",
  };

  function formatShortcutTokens(shortcut) {
    if (!shortcut) return [];
    return shortcut.split("+").map((part) => KEY_LABELS_IT[part] || part.toUpperCase());
  }

  function renderShortcutDisplay(shortcut) {
    shortcutKeysDisplay.innerHTML = "";
    if (isRecordingShortcut) {
      const prompt = document.createElement("span");
      prompt.className = "shortcut-listening";
      prompt.textContent = "Premi la combinazione di tasti...";
      shortcutKeysDisplay.appendChild(prompt);
      return;
    }
    const tokens = formatShortcutTokens(shortcut);
    if (!tokens.length) {
      const empty = document.createElement("span");
      empty.className = "shortcut-listening";
      empty.textContent = "Clicca per registrare";
      shortcutKeysDisplay.appendChild(empty);
      return;
    }
    tokens.forEach((tok, idx) => {
      if (idx > 0) {
        const plus = document.createElement("span");
        plus.className = "shortcut-plus";
        plus.textContent = "+";
        shortcutKeysDisplay.appendChild(plus);
      }
      const kbd = document.createElement("kbd");
      kbd.className = "keycap";
      kbd.textContent = tok;
      shortcutKeysDisplay.appendChild(kbd);
    });
  }

  function startShortcutRecording() {
    isRecordingShortcut = true;
    shortcutRecorderBtn.classList.add("recording");
    renderShortcutDisplay(draftSettings?.global_shortcut || "");
    shortcutRecorderBtn.focus();
  }

  function stopShortcutRecording() {
    if (!isRecordingShortcut) return;
    isRecordingShortcut = false;
    shortcutRecorderBtn.classList.remove("recording");
    renderShortcutDisplay(draftSettings?.global_shortcut || "");
  }

  shortcutRecorderBtn.addEventListener("click", () => {
    if (isRecordingShortcut) stopShortcutRecording();
    else startShortcutRecording();
  });

  window.addEventListener("keydown", (e) => {
    if (isRecordingShortcut) {
      e.preventDefault();
      e.stopPropagation();

      if (e.key === "Escape") {
        stopShortcutRecording();
        return;
      }

      const modOnly = ["Control", "Shift", "Alt", "Meta", "OS"].includes(e.key);
      if (modOnly) return;

      const parts = [];
      if (e.ctrlKey) parts.push("Ctrl");
      if (e.altKey) parts.push("Alt");
      if (e.shiftKey) parts.push("Shift");
      if (e.metaKey) parts.push("Super");

      if (parts.length === 0) {
        return;
      }

      let mainKey = e.code === "Space" || e.key === " " ? "Space" : e.key.length === 1 ? e.key.toUpperCase() : e.key;
      if (mainKey.startsWith("Key") && mainKey.length === 4) mainKey = mainKey.slice(3);
      parts.push(mainKey);

      const combo = parts.join("+");
      draftSettings.global_shortcut = combo;
      stopShortcutRecording();
      syncShortcutSelect(combo);
      markChanged();
      return;
    }

    if (e.key === "Escape") {
      if (openCustomSelect) {
        e.stopPropagation();
        openCustomSelect.close();
        return;
      }
      if (flatColorPickerOpen) {
        e.stopPropagation();
        closeFlatColorPicker();
        return;
      }
      tryCloseModal();
    }
  });

  function syncShortcutSelect(shortcutVal) {
    const val = shortcutVal == null ? "Alt+G" : shortcutVal;
    const isPreset = SHORTCUT_PRESETS.some((p) => p.value !== "__custom__" && p.value === val);
    if (isPreset) {
      csGlobalShortcut.setValue(val);
      rowCustomShortcut.hidden = true;
    } else {
      csGlobalShortcut.setValue("__custom__");
      rowCustomShortcut.hidden = false;
      renderShortcutDisplay(val);
    }
  }

  // --- Audio Devices ---
  function populateAudioSelects(cache) {
    lastAudioCache = cache || { inputs: [], outputs: [] };
    const inputs = lastAudioCache.inputs || [];
    const outputs = lastAudioCache.outputs || [];

    const inOpts = [{ value: "", label: "Predefinito di sistema" }].concat(
      inputs.map((d) => ({ value: d.id, label: d.label }))
    );
    const outOpts = [{ value: "", label: "Predefinito di sistema" }].concat(
      outputs.map((d) => ({ value: d.id, label: d.label }))
    );

    if (draftSettings) {
      if (draftSettings.audio_input_id && !inOpts.some((o) => o.value === draftSettings.audio_input_id)) {
        const lbl = draftSettings.audio_input_label || "Dispositivo salvato";
        inOpts.push({ value: draftSettings.audio_input_id, label: `${lbl} (scollegato)` });
      }
      if (draftSettings.audio_output_id && !outOpts.some((o) => o.value === draftSettings.audio_output_id)) {
        const lbl = draftSettings.audio_output_label || "Dispositivo salvato";
        outOpts.push({ value: draftSettings.audio_output_id, label: `${lbl} (scollegato)` });
      }
    }

    csAudioInput.setOptions(inOpts);
    csAudioOutput.setOptions(outOpts);

    if (draftSettings) {
      csAudioInput.setValue(draftSettings.audio_input_id || "");
      csAudioOutput.setValue(draftSettings.audio_output_id || "");
    }
  }

  async function refreshAudioDevices() {
    try {
      const cache = await invoke("get_audio_devices");
      populateAudioSelects(cache);
    } catch (e) {
      console.error("get_audio_devices error:", e);
    }
  }

  // --- Form Population & Save / Discard ---
  const APP_ICON_OPTIONS = [
    { id: "color", label: "Colorata", thumbClass: "thumb-neutral" },
    { id: "mono_light", label: "Chiara", thumbClass: "thumb-dark" },
    { id: "mono_dark", label: "Scura", thumbClass: "thumb-light" },
    { id: "tile_white", label: "Riquadro", thumbClass: "thumb-neutral" },
  ];

  function resolveIconId(val) {
    return APP_ICON_OPTIONS.some((o) => o.id === val) ? val : "color";
  }

  function syncAppIconUI(iconId) {
    const resolved = resolveIconId(iconId);
    if (appIconPicker) {
      appIconPicker.querySelectorAll(".icon-option").forEach((btn) => {
        const isSel = btn.dataset.icon === resolved;
        btn.classList.toggle("selected", isSel);
        btn.setAttribute("aria-checked", String(isSel));
      });
    }
    if (infoBrandIcon) {
      const nextSrc = `icons/${resolved}.png`;
      if (infoBrandIcon.getAttribute("src") !== nextSrc) {
        infoBrandIcon.setAttribute("src", nextSrc);
      }
    }
    document.querySelectorAll(".ext-app-settings-icon.is-ag").forEach((el) => {
      el.setAttribute("data-app-icon", resolved);
    });
  }

  function buildAppIconPicker() {
    if (!appIconPicker) return;
    appIconPicker.innerHTML = "";
    APP_ICON_OPTIONS.forEach((opt) => {
      const btn = document.createElement("button");
      btn.type = "button";
      btn.className = "icon-option";
      btn.dataset.icon = opt.id;
      btn.setAttribute("role", "radio");
      btn.setAttribute("aria-checked", "false");
      btn.title = opt.label;

      const thumb = document.createElement("span");
      thumb.className = `icon-thumb ${opt.thumbClass}`;

      const img = document.createElement("img");
      img.src = `icons/${opt.id}.png`;
      img.alt = opt.label;
      img.draggable = false;
      thumb.appendChild(img);

      const label = document.createElement("span");
      label.className = "icon-option-label";
      label.textContent = opt.label;

      btn.appendChild(thumb);
      btn.appendChild(label);

      btn.addEventListener("click", () => {
        if (!draftSettings) return;
        if (resolveIconId(draftSettings.app_icon) === opt.id) return;
        draftSettings.app_icon = opt.id;
        syncAppIconUI(opt.id);
        markChanged({ visual: true });
      });

      appIconPicker.appendChild(btn);
    });
  }

  buildAppIconPicker();

  function normalizeDownloadMode(val, pathVal) {
    if (val === "default" || val === "custom" || val === "ask") return val;
    if (val === "fixed") {
      const p = (pathVal || "").trim().toLowerCase();
      const d = (defaultDownloadDir || "").trim().toLowerCase();
      return !p || (d && p === d) ? "default" : "custom";
    }
    return "default";
  }

  function syncDownloadPathUI() {
    if (!draftSettings) return;
    const mode = normalizeDownloadMode(draftSettings.download_mode, draftSettings.download_path);
    if (mode === "ask") {
      rowDownloadPath.hidden = true;
      rowDownloadPath.classList.remove("is-disabled");
      return;
    }
    rowDownloadPath.hidden = false;
    const isDefault = mode === "default";
    rowDownloadPath.classList.toggle("is-disabled", isDefault);
    elDownloadPath.disabled = isDefault;
    if (btnBrowseDownload) btnBrowseDownload.disabled = isDefault;

    if (isDefault) {
      elDownloadPath.value = defaultDownloadDir || draftSettings.download_path || "";
      if (descDownloadPath) {
        descDownloadPath.textContent = "Cartella predefinita dell'app (non modificabile in modalità default)";
      }
    } else {
      elDownloadPath.value = draftSettings.download_path || defaultDownloadDir || "";
      if (descDownloadPath) {
        descDownloadPath.textContent = "Scrivi il percorso o seleziona una cartella con Esplora Risorse";
      }
    }
  }

  function populateForm(s) {
    elAutostart.checked = Boolean(s.autostart);
    elHideOnClose.checked = Boolean(s.hide_on_close);
    if (elAutoCheckUpdates) elAutoCheckUpdates.checked = s.auto_check_updates !== false;
    syncShortcutSelect(s.global_shortcut);
    elDisableFullscreen.checked = Boolean(s.disable_shortcut_fullscreen);

    const freezeSecs = Math.max(0, parseInt(s.deep_freeze_seconds ?? 180, 10) || 0);
    const netSecs = Math.max(0, parseInt(s.tray_network_block_seconds ?? 60, 10) || 0);
    freezeUnit = freezeSecs > 0 && freezeSecs % 60 !== 0 ? "s" : "m";
    netBlockUnit = netSecs > 0 && netSecs % 60 !== 0 ? "s" : "m";
    syncDeveloperUI(s);

    if (elShowViewModeLabels) elShowViewModeLabels.checked = Boolean(s.show_view_mode_labels);
    if (elAppsAlwaysInMenu) elAppsAlwaysInMenu.checked = Boolean(s.apps_always_in_menu);
    renderToolbarItemsList(s);
    renderExternalAppsList(s);

    syncAppIconUI(s.app_icon);
    elFancyStyle.checked = Boolean(s.fancy_style);
    csThemeMode.setValue(s.theme_mode || "system");
    csBackdropMode.setValue(s.backdrop_mode || "acrylic");
    const flatHex = normalizeHex(s.flat_hex_color || "#131314");
    const flatOp = typeof s.flat_opacity === "number" ? clamp01(s.flat_opacity) : 1;
    s.flat_hex_color = flatHex;
    s.flat_opacity = flatOp;
    syncFlatColorUI(flatHex, flatOp);
    const isFlat = s.backdrop_mode === "flat";
    rowFlatHex.hidden = !isFlat;
    if (rowFlatOpacity) rowFlatOpacity.hidden = !isFlat;
    if (!isFlat) closeFlatColorPicker();
    zenPanel.hidden = s.backdrop_mode !== "gradient";
    if (!s.gradient) {
      s.gradient = defaultGradient();
    }
    selectedDotIdx = Math.min(selectedDotIdx, Math.max(0, s.gradient.dots.length - 1));
    renderZenPanel();

    csAudioInput.setValue(s.audio_input_id || "");
    csAudioOutput.setValue(s.audio_output_id || "");
    const dlMode = normalizeDownloadMode(s.download_mode, s.download_path);
    s.download_mode = dlMode;
    csDownloadMode.setValue(dlMode);
    syncDownloadPathUI();

    csPermMic.setValue(normalizePermValue(s.perm_microphone));
    csPermCam.setValue(normalizePermValue(s.perm_camera));
    csPermScreen.setValue(normalizePermValue(s.perm_screen));
    csPermClipboard.setValue(normalizePermValue(s.perm_clipboard));
    csPermNotif.setValue(normalizePermValue(s.perm_notifications));

    updateUnsavedBar();
  }

  async function commitSave() {
    if (!draftSettings) return;
    const themeChanged = !savedSettings || draftSettings.theme_mode !== savedSettings.theme_mode;
    applyTheme(draftSettings);
    try {
      const saved = await invoke("save_settings", {
        newSettings: draftSettings,
        syncThemeToGemini: themeChanged,
      });
      savedSettings = deepClone(saved);
      draftSettings = deepClone(saved);
      renderToolbarItemsList(draftSettings);
      renderExternalAppsList(draftSettings);
      updateUnsavedBar();
    } catch (e) {
      console.error("Failed to save settings:", e);
    }
  }

  function discardChanges() {
    if (!savedSettings) return;
    stopShortcutRecording();
    draftSettings = deepClone(savedSettings);
    applyTheme(draftSettings);
    populateForm(draftSettings);
    invoke("preview_settings", { previewSettings: draftSettings }).catch(() => {});
  }

  function tryCloseModal() {
    if (openCustomSelect) {
      openCustomSelect.close();
    }
    closeFlatColorPicker();
    if (isRecordingShortcut) {
      stopShortcutRecording();
    }
    if (isDirty()) {
      triggerUnsavedAttention();
      return;
    }
    invoke("set_preview_open", { open: false }).catch(() => {});
  }

  saveBtn.addEventListener("click", commitSave);
  discardBtn.addEventListener("click", discardChanges);
  closeSettingsBtn.addEventListener("click", tryCloseModal);
  settingsOverlay.addEventListener("click", (e) => {
    if (e.target === settingsOverlay) tryCloseModal();
  });

  // Tab switching
  navItems.forEach((btn) => {
    btn.addEventListener("click", () => {
      const tab = btn.dataset.tab;
      navItems.forEach((b) => b.classList.toggle("active", b === btn));
      tabPanels.forEach((p) => p.classList.toggle("active", p.dataset.panel === tab));
      const labelEl = btn.querySelector(".nav-label");
      tabHeading.textContent = labelEl ? labelEl.textContent : btn.textContent;
      if (tab === "audio-download") {
        refreshAudioDevices();
      }
    });
  });

  // --- Bind Simple Controls ---
  elAutostart.addEventListener("change", () => {
    draftSettings.autostart = elAutostart.checked;
    markChanged();
  });
  elHideOnClose.addEventListener("change", () => {
    draftSettings.hide_on_close = elHideOnClose.checked;
    markChanged();
  });
  if (elAutoCheckUpdates) {
    elAutoCheckUpdates.addEventListener("change", () => {
      draftSettings.auto_check_updates = elAutoCheckUpdates.checked;
      syncDeveloperUI(draftSettings);
      markChanged();
    });
  }
  if (elShowViewModeLabels) {
    elShowViewModeLabels.addEventListener("change", () => {
      draftSettings.show_view_mode_labels = elShowViewModeLabels.checked;
      markChanged({ visual: true });
    });
  }
  if (elAppsAlwaysInMenu) {
    elAppsAlwaysInMenu.addEventListener("change", () => {
      draftSettings.apps_always_in_menu = elAppsAlwaysInMenu.checked;
      markChanged({ visual: true });
    });
  }
  if (btnAddExternalApp) {
    btnAddExternalApp.addEventListener("click", async () => {
      try {
        const picked = await invoke("pick_external_app");
        if (!picked || !picked.path) return;
        ensureExternalApps(draftSettings);
        const newApp = {
          id: `custom-${Date.now()}-${Math.floor(Math.random() * 1000)}`,
          name: picked.name || "App",
          path: picked.path,
          enabled: true,
          builtin: false,
          icon_data_url: picked.icon_data_url || null,
        };
        draftSettings.external_apps.push(newApp);
        renderExternalAppsList(draftSettings);
        markChanged({ visual: true });
      } catch (e) {
        console.error("pick_external_app error:", e);
      }
    });
  }

  // --- Barra & App helpers (pointer-based drag & drop reordering) ---
  const TOOLBAR_ITEM_LABELS = {
    apps: "App esterne",
    view_mode: "Selettore Desktop / Mobile",
    perf: "Prestazioni",
    downloads: "Download",
    settings: "Impostazioni",
  };
  const TOOLBAR_CANONICAL_IDS = ["apps", "view_mode", "perf", "downloads", "settings"];

  const AG_SETTINGS_COLOR_SVG = `<svg class="ag-svg ag-svg-color" viewBox="0 0 24 24" xmlns="http://www.w3.org/2000/svg">
    <mask height="23" id="ag-set-mask" maskUnits="userSpaceOnUse" width="24" x="0" y="1"><path d="M21.751 22.607c1.34 1.005 3.35.335 1.508-1.508C17.73 15.74 18.904 1 12.037 1 5.17 1 6.342 15.74.815 21.1c-2.01 2.009.167 2.511 1.507 1.506 5.192-3.517 4.857-9.714 9.715-9.714 4.857 0 4.522 6.197 9.714 9.715z" fill="#fff"></path></mask>
    <g mask="url(#ag-set-mask)">
      <g filter="url(#ag-set-f1)"><path d="M-1.018-3.992c-.408 3.591 2.686 6.89 6.91 7.37 4.225.48 7.98-2.043 8.387-5.633.408-3.59-2.686-6.89-6.91-7.37-4.225-.479-7.98 2.043-8.387 5.633z" fill="#FFE432"></path></g>
      <g filter="url(#ag-set-f2)"><path d="M15.269 7.747c1.058 4.557 5.691 7.374 10.348 6.293 4.657-1.082 7.575-5.653 6.516-10.21-1.058-4.556-5.691-7.374-10.348-6.292-4.657 1.082-7.575 5.653-6.516 10.21z" fill="#FC413D"></path></g>
      <g filter="url(#ag-set-f3)"><path d="M-12.443 10.804c1.338 4.703 7.36 7.11 13.453 5.378 6.092-1.733 9.947-6.95 8.61-11.652C8.282-.173 2.26-2.58-3.833-.848-9.925.884-13.78 6.1-12.443 10.804z" fill="#00B95C"></path></g>
      <g filter="url(#ag-set-f4)"><path d="M-7.608 14.703c3.352 3.424 9.126 3.208 12.896-.483 3.77-3.69 4.108-9.459.756-12.883C2.69-2.087-3.083-1.871-6.853 1.82c-3.77 3.69-4.108 9.458-.755 12.883z" fill="#00B95C"></path></g>
      <g filter="url(#ag-set-f5)"><path d="M9.932 27.617c1.04 4.482 5.384 7.303 9.7 6.3 4.316-1.002 6.971-5.448 5.93-9.93-1.04-4.483-5.384-7.304-9.7-6.301-4.316 1.002-6.971 5.448-5.93 9.93z" fill="#3186FF"></path></g>
      <g filter="url(#ag-set-f6)"><path d="M2.572-8.185C.392-3.329 2.778 2.472 7.9 4.771c5.122 2.3 11.042.227 13.222-4.63 2.18-4.855-.205-10.656-5.327-12.955-5.122-2.3-11.042-.227-13.222 4.63z" fill="#FBBC04"></path></g>
      <g filter="url(#ag-set-f7)"><path d="M-3.267 38.686c-5.277-2.072 3.742-19.117 5.984-24.83 2.243-5.712 8.34-8.664 13.616-6.592 5.278 2.071 11.533 13.482 9.29 19.195-2.242 5.713-23.613 14.298-28.89 12.227z" fill="#3186FF"></path></g>
      <g filter="url(#ag-set-f8)"><path d="M28.71 17.471c-1.413 1.649-5.1.808-8.236-1.878-3.135-2.687-4.531-6.201-3.118-7.85 1.412-1.649 5.1-.808 8.235 1.878s4.532 6.2 3.119 7.85z" fill="#749BFF"></path></g>
      <g filter="url(#ag-set-f9)"><path d="M18.163 9.077c5.81 3.93 12.502 4.19 14.946.577 2.443-3.612-.287-9.727-6.098-13.658-5.81-3.931-12.502-4.19-14.946-.577-2.443 3.612.287 9.727 6.098 13.658z" fill="#FC413D"></path></g>
      <g filter="url(#ag-set-f10)"><path d="M-.915 2.684c-1.44 3.473-.97 6.967 1.05 7.804 2.02.837 4.824-1.3 6.264-4.772 1.44-3.473.97-6.967-1.05-7.804-2.02-.837-4.824 1.3-6.264 4.772z" fill="#FFEE48"></path></g>
    </g>
    <defs>
      <filter color-interpolation-filters="sRGB" filterUnits="userSpaceOnUse" height="17.587" id="ag-set-f1" width="19.838" x="-3.288" y="-11.917"><feFlood flood-opacity="0" result="BackgroundImageFix"></feFlood><feBlend in="SourceGraphic" in2="BackgroundImageFix" result="shape"></feBlend><feGaussianBlur stdDeviation="1.117"></feGaussianBlur></filter>
      <filter color-interpolation-filters="sRGB" filterUnits="userSpaceOnUse" height="38.565" id="ag-set-f2" width="38.9" x="4.251" y="-13.493"><feFlood flood-opacity="0" result="BackgroundImageFix"></feFlood><feBlend in="SourceGraphic" in2="BackgroundImageFix" result="shape"></feBlend><feGaussianBlur stdDeviation="5.4"></feGaussianBlur></filter>
      <filter color-interpolation-filters="sRGB" filterUnits="userSpaceOnUse" height="36.517" id="ag-set-f3" width="40.955" x="-21.889" y="-10.592"><feFlood flood-opacity="0" result="BackgroundImageFix"></feFlood><feBlend in="SourceGraphic" in2="BackgroundImageFix" result="shape"></feBlend><feGaussianBlur stdDeviation="4.591"></feGaussianBlur></filter>
      <filter color-interpolation-filters="sRGB" filterUnits="userSpaceOnUse" height="36.595" id="ag-set-f4" width="36.632" x="-19.099" y="-10.278"><feFlood flood-opacity="0" result="BackgroundImageFix"></feFlood><feBlend in="SourceGraphic" in2="BackgroundImageFix" result="shape"></feBlend><feGaussianBlur stdDeviation="4.591"></feGaussianBlur></filter>
      <filter color-interpolation-filters="sRGB" filterUnits="userSpaceOnUse" height="34.087" id="ag-set-f5" width="33.533" x=".981" y="8.758"><feFlood flood-opacity="0" result="BackgroundImageFix"></feFlood><feBlend in="SourceGraphic" in2="BackgroundImageFix" result="shape"></feBlend><feGaussianBlur stdDeviation="4.363"></feGaussianBlur></filter>
      <filter color-interpolation-filters="sRGB" filterUnits="userSpaceOnUse" height="35.276" id="ag-set-f6" width="35.978" x="-6.143" y="-21.659"><feFlood flood-opacity="0" result="BackgroundImageFix"></feFlood><feBlend in="SourceGraphic" in2="BackgroundImageFix" result="shape"></feBlend><feGaussianBlur stdDeviation="3.954"></feGaussianBlur></filter>
      <filter color-interpolation-filters="sRGB" filterUnits="userSpaceOnUse" height="46.523" id="ag-set-f7" width="45.114" x="-11.96" y="-.46"><feFlood flood-opacity="0" result="BackgroundImageFix"></feFlood><feBlend in="SourceGraphic" in2="BackgroundImageFix" result="shape"></feBlend><feGaussianBlur stdDeviation="3.531"></feGaussianBlur></filter>
      <filter color-interpolation-filters="sRGB" filterUnits="userSpaceOnUse" height="24.054" id="ag-set-f8" width="25.094" x="10.485" y=".58"><feFlood flood-opacity="0" result="BackgroundImageFix"></feFlood><feBlend in="SourceGraphic" in2="BackgroundImageFix" result="shape"></feBlend><feGaussianBlur stdDeviation="3.159"></feGaussianBlur></filter>
      <filter color-interpolation-filters="sRGB" filterUnits="userSpaceOnUse" height="30.007" id="ag-set-f9" width="33.508" x="5.833" y="-12.467"><feFlood flood-opacity="0" result="BackgroundImageFix"></feFlood><feBlend in="SourceGraphic" in2="BackgroundImageFix" result="shape"></feBlend><feGaussianBlur stdDeviation="2.669"></feGaussianBlur></filter>
      <filter color-interpolation-filters="sRGB" filterUnits="userSpaceOnUse" height="26.151" id="ag-set-f10" width="22.194" x="-8.355" y="-8.876"><feFlood flood-opacity="0" result="BackgroundImageFix"></feFlood><feBlend in="SourceGraphic" in2="BackgroundImageFix" result="shape"></feBlend><feGaussianBlur stdDeviation="3.303"></feGaussianBlur></filter>
    </defs>
  </svg>`;

  const AG_SETTINGS_MONO_SVG = `<svg class="ag-svg ag-svg-mono" fill="currentColor" fill-rule="evenodd" viewBox="0 0 24 24" xmlns="http://www.w3.org/2000/svg">
    <path d="M21.751 22.607c1.34 1.005 3.35.335 1.508-1.508C17.73 15.74 18.904 1 12.037 1 5.17 1 6.342 15.74.815 21.1c-2.01 2.009.167 2.511 1.507 1.506 5.192-3.517 4.857-9.714 9.715-9.714 4.857 0 4.522 6.197 9.714 9.715z"></path>
  </svg>`;

  const FALLBACK_EXT_APP_SVG = `<svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round">
    <rect x="3" y="3" width="18" height="18" rx="4" />
    <path d="M8 12h8" />
    <path d="M12 8v8" />
  </svg>`;

  const DRAG_GRIP_SVG = `<svg width="14" height="14" viewBox="0 0 16 16" fill="currentColor" aria-hidden="true">
    <circle cx="5.5" cy="3.5" r="1.25" /><circle cx="10.5" cy="3.5" r="1.25" />
    <circle cx="5.5" cy="8" r="1.25" /><circle cx="10.5" cy="8" r="1.25" />
    <circle cx="5.5" cy="12.5" r="1.25" /><circle cx="10.5" cy="12.5" r="1.25" />
  </svg>`;

  function ensureToolbarItems(s) {
    if (!Array.isArray(s.toolbar_items)) s.toolbar_items = [];
    const out = [];
    for (const item of s.toolbar_items) {
      if (item && TOOLBAR_CANONICAL_IDS.includes(item.id) && !out.some((x) => x.id === item.id)) {
        out.push({ id: item.id, visible: item.visible !== false });
      }
    }
    for (const id of TOOLBAR_CANONICAL_IDS) {
      if (!out.some((x) => x.id === id)) out.push({ id, visible: true });
    }
    s.toolbar_items = out;
    return s.toolbar_items;
  }

  function ensureExternalApps(s) {
    if (!Array.isArray(s.external_apps)) s.external_apps = [];
    if (!s.external_apps.some((a) => a && a.id === "antigravity")) {
      s.external_apps.unshift({
        id: "antigravity",
        name: "Antigravity",
        path: "",
        enabled: true,
        builtin: true,
        icon_data_url: null,
      });
    }
    return s.external_apps;
  }

  function attachPointerReorder(container, onReorder) {
    let dragging = null;

    container.addEventListener("pointerdown", (e) => {
      const handle = e.target.closest(".drag-handle");
      if (!handle || e.button !== 0) return;
      const row = handle.closest(".reorder-row");
      if (!row || row.parentElement !== container) return;

      e.preventDefault();
      handle.setPointerCapture(e.pointerId);

      const rows = Array.from(container.querySelectorAll(".reorder-row"));
      const startIndex = rows.indexOf(row);
      if (startIndex < 0) return;

      dragging = {
        pointerId: e.pointerId,
        handle,
        row,
        startY: e.clientY,
        currentIndex: startIndex,
      };
      row.classList.add("is-dragging");
      container.classList.add("is-reordering");
    });

    container.addEventListener("pointermove", (e) => {
      if (!dragging || e.pointerId !== dragging.pointerId) return;
      const dy = e.clientY - dragging.startY;
      dragging.row.style.transform = `translateY(${dy}px)`;

      const siblings = Array.from(container.querySelectorAll(".reorder-row"));
      const dragRect = dragging.row.getBoundingClientRect();
      const dragCenterY = dragRect.top + dragRect.height / 2;

      for (const sib of siblings) {
        if (sib === dragging.row) continue;
        const rect = sib.getBoundingClientRect();
        const midY = rect.top + rect.height / 2;
        const dragIdx = siblings.indexOf(dragging.row);
        const sibIdx = siblings.indexOf(sib);
        if (dragIdx < sibIdx && dragCenterY > midY) {
          container.insertBefore(dragging.row, sib.nextSibling);
          dragging.startY += rect.height + 6;
          dragging.row.style.transform = `translateY(${e.clientY - dragging.startY}px)`;
          break;
        } else if (dragIdx > sibIdx && dragCenterY < midY) {
          container.insertBefore(dragging.row, sib);
          dragging.startY -= rect.height + 6;
          dragging.row.style.transform = `translateY(${e.clientY - dragging.startY}px)`;
          break;
        }
      }
    });

    const finishDrag = (e) => {
      if (!dragging || e.pointerId !== dragging.pointerId) return;
      const { row, currentIndex, handle, pointerId } = dragging;
      dragging = null;
      try {
        handle.releasePointerCapture(pointerId);
      } catch (_) {}
      row.classList.remove("is-dragging");
      row.style.transform = "";
      container.classList.remove("is-reordering");

      const newIndex = Array.from(container.querySelectorAll(".reorder-row")).indexOf(row);
      if (newIndex >= 0 && newIndex !== currentIndex) {
        onReorder(currentIndex, newIndex);
      }
    };

    container.addEventListener("pointerup", finishDrag);
    container.addEventListener("pointercancel", finishDrag);
  }

  function renderToolbarItemsList(s) {
    if (!elToolbarItemsList) return;
    const items = ensureToolbarItems(s);
    elToolbarItemsList.innerHTML = "";

    for (const item of items) {
      const itemId = item.id;
      const row = document.createElement("div");
      row.className = "reorder-row";
      row.dataset.id = itemId;

      const handle = document.createElement("button");
      handle.type = "button";
      handle.className = "drag-handle";
      handle.title = "Tieni premuto e trascina per riordinare";
      handle.innerHTML = DRAG_GRIP_SVG;

      const info = document.createElement("div");
      info.className = "reorder-row-info";
      const title = document.createElement("div");
      title.className = "reorder-row-title";
      title.textContent = TOOLBAR_ITEM_LABELS[itemId] || itemId;
      info.appendChild(title);

      const badge = document.createElement("span");
      badge.className = "reorder-badge" + (item.visible ? " is-visible" : " is-overflow");
      badge.textContent = item.visible ? "In barra" : "Nel menu ⋮";

      const swLabel = document.createElement("label");
      swLabel.className = "switch";
      const swInput = document.createElement("input");
      swInput.type = "checkbox";
      swInput.checked = item.visible !== false;
      const swSlider = document.createElement("span");
      swSlider.className = "slider";
      swLabel.appendChild(swInput);
      swLabel.appendChild(swSlider);

      swInput.addEventListener("change", () => {
        const liveItem = ensureToolbarItems(draftSettings).find((x) => x.id === itemId);
        if (!liveItem) return;
        liveItem.visible = swInput.checked;
        if (itemId === "view_mode") {
          draftSettings.show_view_mode_btn = liveItem.visible;
        }
        badge.className = "reorder-badge" + (liveItem.visible ? " is-visible" : " is-overflow");
        badge.textContent = liveItem.visible ? "In barra" : "Nel menu ⋮";
        markChanged({ visual: true });
      });

      row.appendChild(handle);
      row.appendChild(info);
      row.appendChild(badge);
      row.appendChild(swLabel);
      elToolbarItemsList.appendChild(row);
    }
  }

  function renderExternalAppsList(s) {
    if (!elExternalAppsList) return;
    const apps = ensureExternalApps(s);
    elExternalAppsList.innerHTML = "";
    const iconId = s && s.app_icon ? s.app_icon : "color";

    for (const app of apps) {
      const appId = app.id;
      const row = document.createElement("div");
      row.className = "reorder-row reorder-row-app";
      row.dataset.id = appId;

      const handle = document.createElement("button");
      handle.type = "button";
      handle.className = "drag-handle";
      handle.title = "Tieni premuto e trascina per riordinare";
      handle.innerHTML = DRAG_GRIP_SVG;

      const iconWrap = document.createElement("div");
      iconWrap.className = "ext-app-settings-icon";
      if (app.id === "antigravity") {
        iconWrap.classList.add("is-ag");
        iconWrap.setAttribute("data-app-icon", iconId);
        iconWrap.innerHTML = AG_SETTINGS_COLOR_SVG + AG_SETTINGS_MONO_SVG;
      } else if (app.icon_data_url) {
        const img = document.createElement("img");
        img.src = app.icon_data_url;
        img.alt = "";
        img.draggable = false;
        iconWrap.appendChild(img);
      } else {
        iconWrap.innerHTML = FALLBACK_EXT_APP_SVG;
      }

      const info = document.createElement("div");
      info.className = "reorder-row-info";
      if (app.builtin) {
        const title = document.createElement("div");
        title.className = "reorder-row-title";
        title.textContent = app.name || "Antigravity";
        const sub = document.createElement("div");
        sub.className = "reorder-row-sub";
        sub.textContent = "App integrata";
        info.appendChild(title);
        info.appendChild(sub);
      } else {
        const nameInput = document.createElement("input");
        nameInput.type = "text";
        nameInput.className = "ext-app-name-input";
        nameInput.value = app.name || "";
        nameInput.placeholder = "Nome app";
        nameInput.addEventListener("input", () => {
          const liveApp = ensureExternalApps(draftSettings).find((x) => x.id === appId);
          if (!liveApp) return;
          liveApp.name = nameInput.value;
          markChanged({ visual: true });
        });
        const sub = document.createElement("div");
        sub.className = "reorder-row-sub";
        sub.textContent = app.path || "";
        sub.title = app.path || "";
        info.appendChild(nameInput);
        info.appendChild(sub);
      }

      const swLabel = document.createElement("label");
      swLabel.className = "switch";
      const swInput = document.createElement("input");
      swInput.type = "checkbox";
      swInput.checked = app.enabled !== false;
      const swSlider = document.createElement("span");
      swSlider.className = "slider";
      swLabel.appendChild(swInput);
      swLabel.appendChild(swSlider);

      swInput.addEventListener("change", () => {
        const liveApp = ensureExternalApps(draftSettings).find((x) => x.id === appId);
        if (!liveApp) return;
        liveApp.enabled = swInput.checked;
        if (appId === "antigravity") {
          draftSettings.show_antigravity_btn = liveApp.enabled;
        }
        markChanged({ visual: true });
      });

      row.appendChild(handle);
      row.appendChild(iconWrap);
      row.appendChild(info);

      if (!app.builtin) {
        const delBtn = document.createElement("button");
        delBtn.type = "button";
        delBtn.className = "icon-btn-danger";
        delBtn.title = "Rimuovi app";
        delBtn.setAttribute("aria-label", `Rimuovi ${app.name || "app"}`);
        delBtn.innerHTML = `<svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><polyline points="3 6 5 6 21 6" /><path d="M19 6l-1 14a2 2 0 0 1-2 2H8a2 2 0 0 1-2-2L5 6" /><path d="M10 11v6M14 11v6" /><path d="M9 6V4a1 1 0 0 1 1-1h4a1 1 0 0 1 1 1v2" /></svg>`;
        delBtn.addEventListener("click", () => {
          const liveApps = ensureExternalApps(draftSettings);
          const idx = liveApps.findIndex((x) => x.id === appId);
          if (idx >= 0) {
            liveApps.splice(idx, 1);
            renderExternalAppsList(draftSettings);
            markChanged({ visual: true });
          }
        });
        row.appendChild(delBtn);
      }

      row.appendChild(swLabel);
      elExternalAppsList.appendChild(row);
    }
  }

  if (elToolbarItemsList) {
    attachPointerReorder(elToolbarItemsList, (fromIdx, toIdx) => {
      const list = ensureToolbarItems(draftSettings);
      const [moved] = list.splice(fromIdx, 1);
      list.splice(toIdx, 0, moved);
      markChanged({ visual: true });
    });
  }

  if (elExternalAppsList) {
    attachPointerReorder(elExternalAppsList, (fromIdx, toIdx) => {
      const list = ensureExternalApps(draftSettings);
      const [moved] = list.splice(fromIdx, 1);
      list.splice(toIdx, 0, moved);
      markChanged({ visual: true });
    });
  }
  elDisableFullscreen.addEventListener("change", () => {
    draftSettings.disable_shortcut_fullscreen = elDisableFullscreen.checked;
    markChanged();
  });

  elFancyStyle.addEventListener("change", () => {
    draftSettings.fancy_style = elFancyStyle.checked;
    markChanged({ visual: true });
  });

  // --- Custom Flat Color Picker (HSV + Opacity) ---
  const FLAT_COLOR_PRESETS = [
    "#131314",
    "#1e1f22",
    "#1b263b",
    "#2d1b3d",
    "#163547",
    "#2c2f36",
    "#e8eaed",
    "#f3f4f6",
    "#8ab4f8",
    "#f28b82",
  ];

  let flatColorPickerOpen = false;
  let flatColorState = { h: 240, s: 0.05, v: 0.08, a: 1 };
  let flatPopover = null;
  let cpSvArea = null;
  let cpSvThumb = null;
  let cpHueArea = null;
  let cpHueThumb = null;
  let cpAlphaArea = null;
  let cpAlphaFill = null;
  let cpAlphaThumb = null;
  let cpPreviewFill = null;
  let cpHexInput = null;
  let cpAlphaVal = null;

  function clamp01(n) {
    return Math.max(0, Math.min(1, Number.isFinite(Number(n)) ? Number(n) : 1));
  }

  function normalizeHex(hex) {
    const raw = (hex || "").trim();
    if (/^#[0-9a-fA-F]{6}$/.test(raw)) return raw.toLowerCase();
    if (/^[0-9a-fA-F]{6}$/.test(raw)) return `#${raw.toLowerCase()}`;
    return "#131314";
  }

  function hexToRgbObj(hex) {
    const clean = normalizeHex(hex).slice(1);
    return {
      r: parseInt(clean.slice(0, 2), 16),
      g: parseInt(clean.slice(2, 4), 16),
      b: parseInt(clean.slice(4, 6), 16),
    };
  }

  function rgbToHsv(r, g, b) {
    const rn = r / 255;
    const gn = g / 255;
    const bn = b / 255;
    const max = Math.max(rn, gn, bn);
    const min = Math.min(rn, gn, bn);
    const d = max - min;
    let h = 0;
    if (d !== 0) {
      if (max === rn) h = ((gn - bn) / d) % 6;
      else if (max === gn) h = (bn - rn) / d + 2;
      else h = (rn - gn) / d + 4;
      h *= 60;
      if (h < 0) h += 360;
    }
    const s = max === 0 ? 0 : d / max;
    return { h, s, v: max };
  }

  function hsvToHex(h, s, v) {
    const c = v * s;
    const x = c * (1 - Math.abs(((h / 60) % 2) - 1));
    const m = v - c;
    let rn = 0;
    let gn = 0;
    let bn = 0;
    if (h < 60) [rn, gn, bn] = [c, x, 0];
    else if (h < 120) [rn, gn, bn] = [x, c, 0];
    else if (h < 180) [rn, gn, bn] = [0, c, x];
    else if (h < 240) [rn, gn, bn] = [0, x, c];
    else if (h < 300) [rn, gn, bn] = [x, 0, c];
    else [rn, gn, bn] = [c, 0, x];
    const toHex = (n) => Math.round((n + m) * 255).toString(16).padStart(2, "0");
    return `#${toHex(rn)}${toHex(gn)}${toHex(bn)}`;
  }

  function hexAlphaRgba(hex, a) {
    const { r, g, b } = hexToRgbObj(hex);
    return `rgba(${r}, ${g}, ${b}, ${clamp01(a).toFixed(3)})`;
  }

  function ensureFlatColorPopover() {
    if (flatPopover) return flatPopover;
    const pop = document.createElement("div");
    pop.className = "color-popover";
    pop.setAttribute("role", "dialog");
    pop.setAttribute("aria-label", "Selettore colore piatto");
    pop.hidden = true;

    pop.innerHTML = `
      <div class="cp-sv">
        <div class="cp-sv-thumb"></div>
      </div>
      <div class="cp-sliders-row">
        <div class="cp-preview-box">
          <div class="cp-preview-fill"></div>
        </div>
        <div class="cp-bars">
          <div class="cp-bar cp-hue" title="Tonalità">
            <div class="cp-bar-thumb"></div>
          </div>
          <div class="cp-bar cp-alpha" title="Trasparenza">
            <div class="cp-alpha-fill"></div>
            <div class="cp-bar-thumb"></div>
          </div>
        </div>
      </div>
      <div class="cp-inputs-row">
        <div class="cp-hex-wrap">
          <span class="cp-field-label">HEX</span>
          <input type="text" class="cp-hex-input" maxlength="7" spellcheck="false" />
        </div>
        <div class="cp-alpha-readout">
          <span class="cp-field-label">Opacità</span>
          <span class="cp-alpha-val">100%</span>
        </div>
      </div>
      <div class="cp-presets"></div>
    `;

    pop.addEventListener("click", (e) => e.stopPropagation());
    pop.addEventListener("mousedown", (e) => e.stopPropagation());

    document.body.appendChild(pop);
    flatPopover = pop;
    cpSvArea = pop.querySelector(".cp-sv");
    cpSvThumb = pop.querySelector(".cp-sv-thumb");
    cpHueArea = pop.querySelector(".cp-hue");
    cpHueThumb = pop.querySelector(".cp-hue .cp-bar-thumb");
    cpAlphaArea = pop.querySelector(".cp-alpha");
    cpAlphaFill = pop.querySelector(".cp-alpha-fill");
    cpAlphaThumb = pop.querySelector(".cp-alpha .cp-bar-thumb");
    cpPreviewFill = pop.querySelector(".cp-preview-fill");
    cpHexInput = pop.querySelector(".cp-hex-input");
    cpAlphaVal = pop.querySelector(".cp-alpha-val");

    const presetsEl = pop.querySelector(".cp-presets");
    FLAT_COLOR_PRESETS.forEach((hex) => {
      const sw = document.createElement("button");
      sw.type = "button";
      sw.className = "cp-preset-dot";
      sw.style.background = hex;
      sw.title = hex.toUpperCase();
      sw.addEventListener("click", () => {
        setFlatColorFromHex(hex, flatColorState.a, true);
      });
      presetsEl.appendChild(sw);
    });

    function bindDrag(el, onPoint) {
      let dragging = false;
      const handle = (e) => {
        const rect = el.getBoundingClientRect();
        const x = clamp01((e.clientX - rect.left) / rect.width);
        const y = clamp01((e.clientY - rect.top) / rect.height);
        onPoint(x, y);
      };
      el.addEventListener("pointerdown", (e) => {
        dragging = true;
        el.setPointerCapture(e.pointerId);
        handle(e);
      });
      el.addEventListener("pointermove", (e) => {
        if (!dragging) return;
        handle(e);
      });
      el.addEventListener("pointerup", (e) => {
        dragging = false;
        try { el.releasePointerCapture(e.pointerId); } catch (_) {}
      });
    }

    bindDrag(cpSvArea, (x, y) => {
      flatColorState.s = x;
      flatColorState.v = 1 - y;
      emitFlatColorChange();
    });

    bindDrag(cpHueArea, (x) => {
      flatColorState.h = x * 360;
      emitFlatColorChange();
    });

    bindDrag(cpAlphaArea, (x) => {
      flatColorState.a = x;
      emitFlatColorChange();
    });

    cpHexInput.addEventListener("input", () => {
      const val = cpHexInput.value.trim();
      if (/^#?[0-9a-fA-F]{6}$/.test(val)) {
        setFlatColorFromHex(normalizeHex(val), flatColorState.a, true);
      }
    });

    return pop;
  }

  function renderFlatColorPopover() {
    if (!flatPopover) return;
    const hex = hsvToHex(flatColorState.h, flatColorState.s, flatColorState.v);
    const pct = Math.round(clamp01(flatColorState.a) * 100);
    const pureHue = hsvToHex(flatColorState.h, 1, 1);

    cpSvArea.style.backgroundColor = pureHue;
    cpSvThumb.style.left = `${(flatColorState.s * 100).toFixed(2)}%`;
    cpSvThumb.style.top = `${((1 - flatColorState.v) * 100).toFixed(2)}%`;

    cpHueThumb.style.left = `${((flatColorState.h / 360) * 100).toFixed(2)}%`;

    cpAlphaFill.style.background = `linear-gradient(to right, ${hexAlphaRgba(hex, 0)}, ${hex})`;
    cpAlphaThumb.style.left = `${pct}%`;

    cpPreviewFill.style.background = hexAlphaRgba(hex, flatColorState.a);
    if (document.activeElement !== cpHexInput) {
      cpHexInput.value = hex.toUpperCase();
    }
    cpAlphaVal.textContent = `${pct}%`;
  }

  function syncFlatColorUI(hex, opacity) {
    const clean = normalizeHex(hex);
    const op = clamp01(opacity);
    const pct = Math.round(op * 100);
    const { r, g, b } = hexToRgbObj(clean);
    flatColorState = { ...rgbToHsv(r, g, b), a: op };

    if (elFlatSwatchFill) elFlatSwatchFill.style.background = hexAlphaRgba(clean, op);
    if (elFlatText && document.activeElement !== elFlatText) {
      elFlatText.value = clean.toUpperCase();
    }
    if (elFlatOpacity) elFlatOpacity.value = String(pct);
    if (elFlatOpacityVal) elFlatOpacityVal.textContent = `${pct}%`;
    if (flatPopover) renderFlatColorPopover();
  }

  function setFlatColorFromHex(hex, opacity, notify) {
    const clean = normalizeHex(hex);
    const op = clamp01(opacity);
    syncFlatColorUI(clean, op);
    if (draftSettings) {
      draftSettings.flat_hex_color = clean;
      draftSettings.flat_opacity = op;
      if (notify) markChanged({ visual: true });
    }
  }

  function emitFlatColorChange() {
    const hex = hsvToHex(flatColorState.h, flatColorState.s, flatColorState.v);
    const op = clamp01(flatColorState.a);
    const pct = Math.round(op * 100);

    if (elFlatSwatchFill) elFlatSwatchFill.style.background = hexAlphaRgba(hex, op);
    if (elFlatText) elFlatText.value = hex.toUpperCase();
    if (elFlatOpacity) elFlatOpacity.value = String(pct);
    if (elFlatOpacityVal) elFlatOpacityVal.textContent = `${pct}%`;
    renderFlatColorPopover();

    if (draftSettings) {
      draftSettings.flat_hex_color = hex;
      draftSettings.flat_opacity = op;
      markChanged({ visual: true });
    }
  }

  function openFlatColorPicker() {
    if (openCustomSelect) openCustomSelect.close();
    const pop = ensureFlatColorPopover();
    if (draftSettings) {
      syncFlatColorUI(draftSettings.flat_hex_color || "#131314", draftSettings.flat_opacity ?? 1);
    }
    pop.hidden = false;
    flatColorPickerOpen = true;
    elFlatTrigger.setAttribute("aria-expanded", "true");

    const rect = elFlatTrigger.getBoundingClientRect();
    const popW = 248;
    const popH = pop.offsetHeight || 280;
    const left = Math.max(12, Math.min(rect.right - popW, window.innerWidth - popW - 12));
    pop.style.left = `${left}px`;
    const spaceBelow = window.innerHeight - rect.bottom - 12;
    if (spaceBelow < popH && rect.top > popH + 12) {
      pop.style.top = "auto";
      pop.style.bottom = `${window.innerHeight - rect.top + 8}px`;
    } else {
      pop.style.bottom = "auto";
      pop.style.top = `${rect.bottom + 8}px`;
    }
    renderFlatColorPopover();
  }

  function closeFlatColorPicker() {
    if (!flatColorPickerOpen) return;
    flatColorPickerOpen = false;
    if (flatPopover) flatPopover.hidden = true;
    if (elFlatTrigger) elFlatTrigger.setAttribute("aria-expanded", "false");
  }

  if (elFlatTrigger) {
    elFlatTrigger.addEventListener("click", (e) => {
      e.stopPropagation();
      if (flatColorPickerOpen) closeFlatColorPicker();
      else openFlatColorPicker();
    });
  }

  elFlatText.addEventListener("input", () => {
    const val = elFlatText.value.trim();
    if (/^#?[0-9a-fA-F]{6}$/.test(val)) {
      setFlatColorFromHex(normalizeHex(val), draftSettings?.flat_opacity ?? 1, true);
    }
  });

  if (elFlatOpacity) {
    elFlatOpacity.addEventListener("input", () => {
      const pct = Math.max(0, Math.min(100, Number(elFlatOpacity.value) || 0));
      const op = pct / 100;
      flatColorState.a = op;
      if (elFlatOpacityVal) elFlatOpacityVal.textContent = `${pct}%`;
      const hex = normalizeHex(draftSettings?.flat_hex_color || "#131314");
      if (elFlatSwatchFill) elFlatSwatchFill.style.background = hexAlphaRgba(hex, op);
      if (flatPopover) renderFlatColorPopover();
      if (draftSettings) {
        draftSettings.flat_opacity = op;
        markChanged({ visual: true });
      }
    });
  }

  elDownloadPath.addEventListener("input", () => {
    if (draftSettings.download_mode !== "custom") return;
    draftSettings.download_path = elDownloadPath.value.trim();
    markChanged();
  });

  if (btnBrowseDownload) {
    btnBrowseDownload.addEventListener("click", async () => {
      if (!draftSettings || draftSettings.download_mode !== "custom") return;
      try {
        const chosen = await invoke("pick_download_folder", {
          initialPath: draftSettings.download_path || defaultDownloadDir || null,
        });
        if (chosen && typeof chosen === "string") {
          draftSettings.download_path = chosen;
          elDownloadPath.value = chosen;
          markChanged();
        }
      } catch (e) {
        console.error("pick_download_folder error:", e);
      }
    });
  }

  checkUpdatesBtn.addEventListener("click", async () => {
    if (checkUpdatesBtn.disabled) return;
    checkUpdatesBtn.disabled = true;
    updateStatusMsg.textContent = "Verifica disponibilità aggiornamenti…";
    try {
      const res = await invoke("check_for_updates");
      if (res && res.available) {
        updateStatusMsg.textContent = `Nuova versione disponibile: v${res.version} (attuale v${res.current_version}).`;
      } else {
        updateStatusMsg.textContent = `Hai già l'ultima versione (v${res?.current_version || "1.0.0"}).`;
      }
    } catch (err) {
      updateStatusMsg.textContent = typeof err === "string" ? err : "Impossibile verificare gli aggiornamenti.";
    } finally {
      checkUpdatesBtn.disabled = false;
    }
  });

  // --- Zen Browser Gradient Picker Logic ---
  const HARMONIES = ["analogous", "complementary", "triadic", "split", "free"];
  const HARMONY_NAMES = {
    analogous: "Analoghi",
    complementary: "Complementari",
    triadic: "Triadici",
    split: "Complementari divisi",
    free: "Libero",
  };
  const HARMONY_OFFSETS = {
    analogous: [42, -42],
    complementary: [180, 150],
    triadic: [120, 240],
    split: [150, 210],
  };

  function defaultGradient() {
    return {
      dots: [
        { x: 0.52, y: 0.24, color: "#2b3780" },
        { x: 0.30, y: 0.33, color: "#215a78" },
        { x: 0.74, y: 0.30, color: "#6a2b6e" },
      ],
      harmony: "analogous",
      tone: "dark",
      contrast: 0.85,
      grain: 0.18,
      angle: 135,
    };
  }

  function hslToHex(h, s, l) {
    const sNorm = s / 100;
    const lNorm = l / 100;
    const a = sNorm * Math.min(lNorm, 1 - lNorm);
    const f = (n) => {
      const k = (n + h / 30) % 12;
      const color = lNorm - a * Math.max(Math.min(k - 3, 9 - k, 1), -1);
      return Math.round(255 * color).toString(16).padStart(2, "0");
    };
    return `#${f(0)}${f(8)}${f(4)}`;
  }

  function hexToHsl(hex) {
    const clean = (hex || "#1b1f4a").replace("#", "");
    if (clean.length !== 6) return { h: 220, s: 60, l: 42 };
    const r = parseInt(clean.slice(0, 2), 16) / 255;
    const g = parseInt(clean.slice(2, 4), 16) / 255;
    const b = parseInt(clean.slice(4, 6), 16) / 255;
    const max = Math.max(r, g, b);
    const min = Math.min(r, g, b);
    let h = 0;
    let s = 0;
    const l = (max + min) / 2;
    if (max !== min) {
      const d = max - min;
      s = l > 0.5 ? d / (2 - max - min) : d / (max + min);
      switch (max) {
        case r:
          h = (g - b) / d + (g < b ? 6 : 0);
          break;
        case g:
          h = (b - r) / d + 2;
          break;
        case b:
          h = (r - g) / d + 4;
          break;
      }
      h /= 6;
    }
    return { h: h * 360, s: s * 100, l: l * 100 };
  }

  function hexToDotPosition(hex) {
    const { h, s } = hexToHsl(hex);
    const rad = ((h - 90) * Math.PI) / 180;
    const dist = Math.max(0.12, Math.min(0.42, (s / 100) * 0.42));
    return clampDot(0.5 + Math.cos(rad) * dist, 0.5 + Math.sin(rad) * dist);
  }

  function hexToRgba(hex, alpha) {
    const clean = (hex || "#1b1f4a").replace("#", "");
    if (clean.length !== 6) return `rgba(27, 31, 74, ${alpha})`;
    const r = parseInt(clean.slice(0, 2), 16);
    const g = parseInt(clean.slice(2, 4), 16);
    const b = parseInt(clean.slice(4, 6), 16);
    return `rgba(${r}, ${g}, ${b}, ${alpha.toFixed(3)})`;
  }

  function buildZenGradientCss(gradient) {
    const dots =
      gradient && gradient.dots && gradient.dots.length
        ? gradient.dots
        : [{ x: 0.52, y: 0.24, color: "#2b3780" }];
    const alpha = Math.max(0.2, Math.min(1, Number(gradient?.contrast ?? 0.85)));

    if (dots.length === 1) {
      const c = hexToRgba(dots[0].color, alpha);
      const cSoft = hexToRgba(dots[0].color, alpha * 0.65);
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
      return `radial-gradient(circle at ${px}% ${py}%, ${hexToRgba(d.color, alpha)} 0%, ${hexToRgba(d.color, 0)} 74%)`;
    });
    const base = `linear-gradient(${Math.round(gradient?.angle ?? 135)}deg, ${hexToRgba(dots[0].color, alpha * 0.92)}, ${hexToRgba(dots[1].color, alpha * 0.92)}, ${hexToRgba(dots[2].color, alpha * 0.92)})`;
    return `${radials.join(", ")}, ${base}`;
  }

  function dotToColor(x, y, tone) {
    const dx = x - 0.5;
    const dy = y - 0.5;
    let deg = (Math.atan2(dy, dx) * 180) / Math.PI + 90;
    if (deg < 0) deg += 360;
    const dist = Math.min(1, Math.hypot(dx, dy) * 2.1);
    const sat = Math.round(24 + dist * 72);
    const effectiveDark =
      tone === "dark" ||
      (tone === "auto" && resolveEffectiveTheme(draftSettings?.theme_mode || "system") === "dark");
    const light = effectiveDark
      ? Math.round(52 - dist * 16) // 36%..52%: scuro ma vivido e leggibile
      : Math.round(84 - dist * 18); // 66%..84%: chiaro e pastello
    return hslToHex(deg, sat, light);
  }

  function clampDot(x, y) {
    return {
      x: Math.max(0.08, Math.min(0.92, x)),
      y: Math.max(0.14, Math.min(0.86, y)),
    };
  }

  function syncSecondaryDotsFromPrimary() {
    const g = draftSettings?.gradient;
    if (!g || !g.dots || g.dots.length === 0) return;
    const p = g.dots[0];
    p.color = dotToColor(p.x, p.y, g.tone);

    if (g.harmony === "free") {
      for (let i = 1; i < g.dots.length; i++) {
        g.dots[i].color = dotToColor(g.dots[i].x, g.dots[i].y, g.tone);
      }
      return;
    }

    const dx = p.x - 0.5;
    const dy = p.y - 0.5;
    const baseAngle = Math.atan2(dy, dx);
    const radius = Math.max(0.14, Math.min(0.40, Math.hypot(dx, dy)));
    const offsets = HARMONY_OFFSETS[g.harmony] || HARMONY_OFFSETS.analogous;

    for (let i = 1; i < g.dots.length; i++) {
      const offRad = ((offsets[i - 1] || 120) * Math.PI) / 180;
      const a = baseAngle + offRad;
      const c = clampDot(0.5 + Math.cos(a) * radius, 0.5 + Math.sin(a) * radius);
      g.dots[i].x = c.x;
      g.dots[i].y = c.y;
      g.dots[i].color = dotToColor(c.x, c.y, g.tone);
    }
  }

  function renderDotsList(g) {
    zenDotsList.innerHTML = "";
    g.dots.forEach((dot, idx) => {
      const row = document.createElement("div");
      row.className = `zen-dot-item ${idx === selectedDotIdx ? "selected" : ""}`;
      row.addEventListener("click", () => {
        selectedDotIdx = idx;
        renderZenPanel();
      });

      const picker = document.createElement("input");
      picker.type = "color";
      picker.className = "zen-dot-swatch";
      picker.value = dot.color;
      picker.addEventListener("click", (e) => e.stopPropagation());
      picker.addEventListener("input", () => {
        selectedDotIdx = idx;
        dot.color = picker.value;
        const pos = hexToDotPosition(picker.value);
        dot.x = pos.x;
        dot.y = pos.y;
        if (idx > 0) g.harmony = "free";
        renderZenPanel();
        markChanged({ visual: true });
      });

      const name = document.createElement("span");
      name.className = "zen-dot-name";
      name.textContent = idx === 0 ? "Primario" : `Punto ${idx + 1}`;

      const hexInput = document.createElement("input");
      hexInput.type = "text";
      hexInput.className = "zen-dot-hex";
      hexInput.maxLength = 7;
      hexInput.value = dot.color.toUpperCase();
      hexInput.addEventListener("click", (e) => e.stopPropagation());
      hexInput.addEventListener("input", () => {
        const val = hexInput.value.trim();
        if (/^#[0-9a-fA-F]{6}$/.test(val)) {
          selectedDotIdx = idx;
          dot.color = val.toLowerCase();
          const pos = hexToDotPosition(dot.color);
          dot.x = pos.x;
          dot.y = pos.y;
          if (idx > 0) g.harmony = "free";
          renderZenPanel();
          markChanged({ visual: true });
        }
      });

      row.appendChild(picker);
      row.appendChild(name);
      row.appendChild(hexInput);
      zenDotsList.appendChild(row);
    });
  }

  function renderZenPanel() {
    if (!draftSettings || !draftSettings.gradient) return;
    const g = draftSettings.gradient;
    const count = g.dots.length;

    zenHarmonyLabel.textContent = `${HARMONY_NAMES[g.harmony] || "Analoghi"} • ${count} ${count === 1 ? "punto" : "punti"}`;
    zenLivePreview.style.background = buildZenGradientCss(g);

    zenToneBtns.forEach((btn) => {
      btn.classList.toggle("active", btn.dataset.tone === (g.tone || "dark"));
    });

    zenHarmonyPills.forEach((pill) => {
      pill.classList.toggle("active", pill.dataset.harmony === (g.harmony || "analogous"));
    });

    zenDotsLayer.innerHTML = "";
    g.dots.forEach((dot, idx) => {
      const el = document.createElement("div");
      el.className = `zen-dot ${idx === 0 ? "primary" : "secondary"} ${idx === selectedDotIdx ? "selected" : ""}`;
      el.style.left = `${(dot.x * 100).toFixed(2)}%`;
      el.style.top = `${(dot.y * 100).toFixed(2)}%`;
      el.style.background = dot.color;
      el.dataset.idx = String(idx);
      zenDotsLayer.appendChild(el);
    });

    renderDotsList(g);

    const contrastPct = ((Math.max(0.2, Math.min(1, g.contrast)) - 0.2) / 0.8) * 100;
    zenContrastThumb.style.left = `${contrastPct.toFixed(1)}%`;
    zenContrastVal.textContent = `${Math.round(g.contrast * 100)}%`;

    const grainDeg = (Math.max(0, Math.min(1, g.grain)) - 0.5) * 270;
    zenDialKnob.style.transform = `rotate(${grainDeg.toFixed(1)}deg)`;
    zenGrainVal.textContent = `${Math.round(g.grain * 100)}%`;

    const angle = Math.round(g.angle ?? 135);
    zenAngleRange.value = String(angle);
    zenAngleVal.textContent = `${angle}°`;
  }

  // Wheel & Dots drag
  let activeDotIdx = -1;
  function updateDotFromPointer(clientX, clientY, idx) {
    const rect = zenWheel.getBoundingClientRect();
    const pos = clampDot((clientX - rect.left) / rect.width, (clientY - rect.top) / rect.height);
    const g = draftSettings.gradient;
    selectedDotIdx = idx;
    g.dots[idx].x = pos.x;
    g.dots[idx].y = pos.y;
    if (idx === 0) {
      syncSecondaryDotsFromPrimary();
    } else {
      g.harmony = "free";
      g.dots[idx].color = dotToColor(pos.x, pos.y, g.tone);
    }
    renderZenPanel();
    markChanged({ visual: true });
  }

  zenWheel.addEventListener("mousedown", (e) => {
    if (e.target.closest(".zen-tone-bar") || e.target.closest(".zen-bottom-bar")) return;
    const dotEl = e.target.closest(".zen-dot");
    if (dotEl) {
      activeDotIdx = Number(dotEl.dataset.idx);
      selectedDotIdx = activeDotIdx;
      renderZenPanel();
    } else {
      activeDotIdx = selectedDotIdx >= 0 && selectedDotIdx < draftSettings.gradient.dots.length ? selectedDotIdx : 0;
      updateDotFromPointer(e.clientX, e.clientY, activeDotIdx);
    }
  });

  window.addEventListener("mousemove", (e) => {
    if (activeDotIdx >= 0) {
      updateDotFromPointer(e.clientX, e.clientY, activeDotIdx);
    }
  });
  window.addEventListener("mouseup", () => {
    activeDotIdx = -1;
  });

  zenToneBtns.forEach((btn) => {
    btn.addEventListener("click", () => {
      draftSettings.gradient.tone = btn.dataset.tone;
      syncSecondaryDotsFromPrimary();
      renderZenPanel();
      markChanged({ visual: true });
    });
  });

  zenAddDotBtn.addEventListener("click", () => {
    const g = draftSettings.gradient;
    if (g.dots.length >= 3) return;
    g.dots.push({ x: 0.72, y: 0.34, color: "#6a2b6e" });
    if (g.harmony === "free") g.harmony = "analogous";
    syncSecondaryDotsFromPrimary();
    selectedDotIdx = g.dots.length - 1;
    renderZenPanel();
    markChanged({ visual: true });
  });

  zenRemoveDotBtn.addEventListener("click", () => {
    const g = draftSettings.gradient;
    if (g.dots.length <= 1) return;
    g.dots.pop();
    selectedDotIdx = Math.min(selectedDotIdx, g.dots.length - 1);
    syncSecondaryDotsFromPrimary();
    renderZenPanel();
    markChanged({ visual: true });
  });

  zenHarmonyBtn.addEventListener("click", () => {
    const g = draftSettings.gradient;
    const nextIdx = (HARMONIES.indexOf(g.harmony) + 1) % HARMONIES.length;
    g.harmony = HARMONIES[nextIdx];
    syncSecondaryDotsFromPrimary();
    renderZenPanel();
    markChanged({ visual: true });
  });

  zenHarmonyPills.forEach((pill) => {
    pill.addEventListener("click", () => {
      draftSettings.gradient.harmony = pill.dataset.harmony;
      syncSecondaryDotsFromPrimary();
      renderZenPanel();
      markChanged({ visual: true });
    });
  });

  zenPresets.forEach((btn) => {
    btn.addEventListener("click", () => {
      const hue = Number(btn.dataset.hue || 220);
      const tone = btn.dataset.tone || "dark";
      const rad = ((hue - 90) * Math.PI) / 180;
      const g = draftSettings.gradient;
      g.tone = tone;
      const pos = clampDot(0.5 + Math.cos(rad) * 0.30, 0.5 + Math.sin(rad) * 0.30);
      g.dots[0].x = pos.x;
      g.dots[0].y = pos.y;
      if (g.harmony === "free") g.harmony = "analogous";
      syncSecondaryDotsFromPrimary();
      selectedDotIdx = 0;
      renderZenPanel();
      markChanged({ visual: true });
    });
  });

  // Wavy contrast slider
  let draggingContrast = false;
  function updateContrastFromClientX(clientX) {
    const rect = zenContrastSlider.getBoundingClientRect();
    const ratio = Math.max(0, Math.min(1, (clientX - rect.left) / rect.width));
    draftSettings.gradient.contrast = Number((0.2 + ratio * 0.8).toFixed(2));
    renderZenPanel();
    markChanged({ visual: true });
  }
  zenContrastSlider.addEventListener("mousedown", (e) => {
    draggingContrast = true;
    updateContrastFromClientX(e.clientX);
  });
  window.addEventListener("mousemove", (e) => {
    if (draggingContrast) updateContrastFromClientX(e.clientX);
  });
  window.addEventListener("mouseup", () => {
    draggingContrast = false;
  });

  // Grain rotary dial
  let draggingGrain = false;
  let grainStartY = 0;
  let grainStartVal = 0;
  zenGrainDial.addEventListener("mousedown", (e) => {
    draggingGrain = true;
    grainStartY = e.clientY;
    grainStartVal = draftSettings.gradient.grain || 0;
  });
  window.addEventListener("mousemove", (e) => {
    if (!draggingGrain) return;
    const delta = (grainStartY - e.clientY) / 120;
    draftSettings.gradient.grain = Math.max(0, Math.min(1, Number((grainStartVal + delta).toFixed(2))));
    renderZenPanel();
    markChanged({ visual: true });
  });
  window.addEventListener("mouseup", () => {
    draggingGrain = false;
  });
  zenGrainDial.addEventListener("dblclick", () => {
    draftSettings.gradient.grain = 0;
    renderZenPanel();
    markChanged({ visual: true });
  });

  zenAngleRange.addEventListener("input", () => {
    draftSettings.gradient.angle = Number(zenAngleRange.value);
    renderZenPanel();
    markChanged({ visual: true });
  });

  if (testNotificationBtn) {
    testNotificationBtn.addEventListener("click", async () => {
      try {
        const kind = await invoke("trigger_test_notification");
        if (devTestNotifDesc) {
          devTestNotifDesc.textContent = `Notifica inviata: ${kind}`;
        }
      } catch (e) {
        console.error("trigger_test_notification error:", e);
      }
    });
  }

  // --- Init ---
  async function init() {
    initSidebarState();
    try {
      systemTheme = await invoke("get_system_theme");
      defaultDownloadDir = (await invoke("get_default_download_dir")) || "";
      const loaded = await invoke("get_settings");
      savedSettings = deepClone(loaded);
      draftSettings = deepClone(loaded);
      applyTheme(draftSettings);
      populateForm(draftSettings);
      refreshAudioDevices();
      refreshLifecycleStatus();
    } catch (e) {
      console.error("Settings init error:", e);
    }

    listen("system-theme-changed", (event) => {
      systemTheme = event.payload || "dark";
      if (draftSettings) applyTheme(draftSettings);
    });

    listen("settings-updated", (event) => {
      if (!event.payload) return;
      savedSettings = deepClone(event.payload);
      if (!isDirty()) {
        draftSettings = deepClone(event.payload);
        applyTheme(draftSettings);
        populateForm(draftSettings);
      }
    });

    listen("audio-devices-updated", (event) => {
      if (!event.payload) return;
      populateAudioSelects(event.payload);
    });

    listen("modal-state-changed", (event) => {
      if (event.payload === true) {
        refreshAudioDevices();
        refreshLifecycleStatus();
      }
    });

    listen("lifecycle-status-changed", (event) => {
      if (event.payload) {
        renderLifecycleStatus(event.payload);
      }
    });

    listen("settings-close-requested", () => {
      tryCloseModal();
    });
  }

  init();
})();
