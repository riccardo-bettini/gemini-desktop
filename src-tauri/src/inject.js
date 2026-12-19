(function () {
  if (window.__geminiDesktopInjected) return;
  window.__geminiDesktopInjected = true;

  var STYLE_ID = "__gemini_desktop_fancy_css";
  var currentFancy = true;

  function buildCss(enabled) {
    if (enabled) {
      return [
        "html {",
        "  background: rgba(0, 0, 0, 0.004) !important;",
        "  background-color: rgba(0, 0, 0, 0.004) !important;",
        "  background-image: none !important;",
        "  width: 100% !important;",
        "  height: 100% !important;",
        "  margin: 0 !important;",
        "  padding: 0 !important;",
        "  overflow: hidden !important;",
        "}",
        "body {",
        "  width: 100% !important;",
        "  height: 100% !important;",
        "  margin: 0 !important;",
        "  border-radius: 12px !important;",
        "  clip-path: inset(0 round 12px) !important;",
        "  overflow: hidden !important;",
        "}",
        "#__gemini_desktop_blur_overlay {",
        "  border-radius: 12px !important;",
        "  clip-path: inset(0 round 12px) !important;",
        "  overflow: hidden !important;",
        "}"
      ].join("\n");
    }
    return [
      "html {",
      "  background: initial !important;",
      "}",
      "body {",
      "  border-radius: 0 !important;",
      "  clip-path: none !important;",
      "}",
      "#__gemini_desktop_blur_overlay {",
      "  border-radius: 0 !important;",
      "  clip-path: none !important;",
      "}"
    ].join("\n");
  }

  function applyFancyCss(enabled) {
    currentFancy = Boolean(enabled);
    var target = document.head || document.documentElement;
    if (!target) return;

    var styleEl = document.getElementById(STYLE_ID);
    if (!styleEl) {
      styleEl = document.createElement("style");
      styleEl.id = STYLE_ID;
      target.appendChild(styleEl);
    } else if (styleEl.parentNode !== target || target.lastElementChild !== styleEl) {
      target.appendChild(styleEl);
    }

    styleEl.textContent = buildCss(currentFancy);
  }

  window.__geminiSetFancy = applyFancyCss;

  var BLUR_OVERLAY_ID = "__gemini_desktop_blur_overlay";
  function ensureBlurOverlay() {
    var existing = document.getElementById(BLUR_OVERLAY_ID);
    if (existing) return existing;
    var root = document.documentElement;
    if (!root) return null;
    var overlay = document.createElement("div");
    overlay.id = BLUR_OVERLAY_ID;
    overlay.style.cssText = [
      "position:fixed",
      "inset:0",
      "z-index:2147483647",
      "pointer-events:none",
      "opacity:0",
      "visibility:hidden",
      "backdrop-filter:blur(6px)",
      "-webkit-backdrop-filter:blur(6px)",
      "background:rgba(0,0,0,0.24)",
      "will-change:opacity",
      "transition:opacity 0.1s ease-out"
    ].join(";");
    root.appendChild(overlay);
    return overlay;
  }

  window.__geminiSetModalBlur = function (enabled) {
    var overlay = ensureBlurOverlay();
    if (!overlay) return;
    if (enabled) {
      overlay.style.visibility = "visible";
      overlay.style.pointerEvents = "auto";
      overlay.style.opacity = "1";
    } else {
      overlay.style.opacity = "0";
      overlay.style.pointerEvents = "none";
      overlay.style.visibility = "hidden";
    }
  };

  var POPOVER_BLUR_PREFIX = "__gemini-popover-blur-";

  function ensurePopoverBlurLayer(key) {
    var id = POPOVER_BLUR_PREFIX + key;
    var existing = document.getElementById(id);
    if (existing) return existing;
    var root = document.documentElement || document.body;
    if (!root) return null;
    var el = document.createElement("div");
    el.id = id;
    el.style.cssText = [
      "position:fixed",
      "z-index:2147483645",
      "pointer-events:none",
      "display:none",
      "backdrop-filter:blur(22px) saturate(145%)",
      "-webkit-backdrop-filter:blur(22px) saturate(145%)",
      "background:transparent",
      "box-sizing:border-box"
    ].join(";");
    root.appendChild(el);
    return el;
  }

  function applyBlurRect(el, rect) {
    if (!el) return;
    if (!rect || rect.w <= 0 || rect.h <= 0) {
      el.style.display = "none";
      return;
    }
    el.style.left = rect.x.toFixed(1) + "px";
    el.style.top = rect.y.toFixed(1) + "px";
    el.style.width = rect.w.toFixed(1) + "px";
    el.style.height = rect.h.toFixed(1) + "px";
    el.style.borderRadius = (rect.r != null ? rect.r : 15) + "px";
    el.style.display = "block";
  }

  var MAX_NOTIF_BLUR_LAYERS = 6;

  window.__geminiSetOverlayBlurs = function (items) {
    var singleKeys = ["downloads", "toolbar_menu"];
    var map = items && typeof items === "object" ? items : {};
    for (var i = 0; i < singleKeys.length; i++) {
      var k = singleKeys[i];
      applyBlurRect(ensurePopoverBlurLayer(k), map[k]);
    }

    // Remove legacy single notification blur box if present.
    var legacyNotif = document.getElementById(POPOVER_BLUR_PREFIX + "notifications");
    if (legacyNotif) legacyNotif.style.display = "none";

    var rawNotifs = map.notifications;
    var notifList = Array.isArray(rawNotifs)
      ? rawNotifs
      : rawNotifs && typeof rawNotifs === "object"
        ? [rawNotifs]
        : [];
    var total = Math.max(notifList.length, MAX_NOTIF_BLUR_LAYERS);
    for (var j = 0; j < total; j++) {
      var rect = j < notifList.length ? notifList[j] : null;
      if (rect) {
        applyBlurRect(ensurePopoverBlurLayer("notifications-" + j), rect);
      } else {
        var existing = document.getElementById(POPOVER_BLUR_PREFIX + "notifications-" + j);
        if (existing) existing.style.display = "none";
      }
    }
  };

  applyFancyCss(currentFancy);
  ensureBlurOverlay();
  if (document.readyState === "loading") {
    document.addEventListener("DOMContentLoaded", function () {
      applyFancyCss(currentFancy);
      ensureBlurOverlay();
    });
  }
  window.addEventListener("load", function () {
    applyFancyCss(currentFancy);
    ensureBlurOverlay();
    initThemeSync();
  });

  // --- Bidirectional Theme Sync ---
  var __applyingFromApp = false;
  var __lastReportedTheme = null;
  var __themeTimer = null;

  function detectGeminiTheme() {
    var body = document.body;
    var root = document.documentElement;
    var bodyCls = body ? body.className || "" : "";
    var rootCls = root ? root.className || "" : "";
    var combined = (bodyCls + " " + rootCls).toLowerCase();

    if (combined.indexOf("dark-theme") !== -1 || combined.indexOf("dark_theme") !== -1) {
      return "dark";
    }
    if (combined.indexOf("light-theme") !== -1 || combined.indexOf("light_theme") !== -1) {
      return "light";
    }
    try {
      var stored = localStorage.getItem("Bard-Theme") || localStorage.getItem("theme-mode");
      if (stored) {
        var s = stored.toLowerCase();
        if (s.indexOf("dark") !== -1) return "dark";
        if (s.indexOf("light") !== -1) return "light";
        if (s.indexOf("system") !== -1) return "system";
      }
    } catch (_) {}
    return null;
  }

  function reportThemeToApp() {
    if (__applyingFromApp) return;
    var detected = detectGeminiTheme();
    if (!detected || detected === __lastReportedTheme) return;
    __lastReportedTheme = detected;
    if (window.__TAURI__ && window.__TAURI__.core && window.__TAURI__.core.invoke) {
      window.__TAURI__.core.invoke("sync_gemini_theme", { geminiTheme: detected }).catch(function () {});
    }
  }

  window.__geminiApplyTheme = function (mode) {
    __applyingFromApp = true;
    __lastReportedTheme = mode;
    try {
      var isDark = mode === "dark" || (mode === "system" && window.matchMedia && window.matchMedia("(prefers-color-scheme: dark)").matches);
      var body = document.body;
      var root = document.documentElement;
      if (root) {
        root.style.colorScheme = mode === "system" ? "light dark" : mode;
      }
      if (body) {
        body.classList.toggle("dark-theme", isDark);
        body.classList.toggle("light-theme", !isDark);
      }
    } catch (_) {}
    setTimeout(function () {
      __applyingFromApp = false;
    }, 350);
  };

  function initThemeSync() {
    var observer = new MutationObserver(function () {
      if (__applyingFromApp) return;
      clearTimeout(__themeTimer);
      __themeTimer = setTimeout(reportThemeToApp, 150);
    });
    if (document.documentElement) {
      observer.observe(document.documentElement, { attributes: true, attributeFilter: ["class", "data-theme", "style"] });
    }
    if (document.body) {
      observer.observe(document.body, { attributes: true, attributeFilter: ["class", "data-theme", "style"] });
    }
  }

  // --- Phase 4+: Audio I/O Association & Screen Capture Control ---
  var __audioCfg = {
    audioInputId: "",
    audioInputLabel: "",
    audioOutputId: "",
    audioOutputLabel: "",
    permScreen: "ask"
  };

  function normalizeDeviceLabel(label) {
    if (!label) return "";
    return String(label)
      .toLowerCase()
      .replace(/^(predefinito|default|comunicazioni|communications)\s*[-–—:]\s*/i, "")
      .replace(/\s*\([0-9a-f]{4}:[0-9a-f]{4}\)\s*$/i, "")
      .replace(/\s+/g, " ")
      .trim();
  }

  function isUnsetOrDefaultDeviceConstraint(devId) {
    if (!devId) return true;
    if (typeof devId === "string") {
      return devId === "default" || devId === "communications";
    }
    if (typeof devId === "object") {
      var val = devId.exact || devId.ideal || "";
      if (Array.isArray(val)) return val.length === 0;
      return !val || val === "default" || val === "communications";
    }
    return false;
  }

  function buildAudioConstraintsWithDevice(constraints, resolvedId) {
    var next = Object.assign({}, constraints);
    if (next.audio === true) {
      next.audio = { deviceId: { exact: resolvedId } };
    } else if (typeof next.audio === "object" && next.audio !== null) {
      next.audio = Object.assign({}, next.audio, { deviceId: { exact: resolvedId } });
    }
    return next;
  }

  function stopStreamTracks(stream) {
    if (!stream || typeof stream.getTracks !== "function") return;
    var tracks = stream.getTracks();
    for (var i = 0; i < tracks.length; i++) {
      try {
        tracks[i].stop();
      } catch (_) {}
    }
  }

  function resolveBrowserDeviceId(kind, savedId, savedLabel) {
    if (!savedId && !savedLabel) return Promise.resolve("");
    if (!navigator.mediaDevices || typeof navigator.mediaDevices.enumerateDevices !== "function") {
      return Promise.resolve("");
    }
    return navigator.mediaDevices.enumerateDevices().then(function (devices) {
      var list = [];
      for (var i = 0; i < devices.length; i++) {
        if (devices[i].kind === kind) list.push(devices[i]);
      }
      // 1. Exact deviceId match (e.g., WebView2 id saved directly)
      if (savedId) {
        for (var j = 0; j < list.length; j++) {
          if (list[j].deviceId === savedId) return list[j].deviceId;
        }
      }
      // 2. Normalized label match (maps Windows Core Audio friendly name to WebView2 deviceId)
      var target = normalizeDeviceLabel(savedLabel);
      if (target) {
        for (var k = 0; k < list.length; k++) {
          var cand = normalizeDeviceLabel(list[k].label);
          if (cand && cand === target && list[k].deviceId && list[k].deviceId !== "default" && list[k].deviceId !== "communications") {
            return list[k].deviceId;
          }
        }
        for (var m = 0; m < list.length; m++) {
          var cand2 = normalizeDeviceLabel(list[m].label);
          if (cand2 && (cand2.indexOf(target) !== -1 || target.indexOf(cand2) !== -1) && list[m].deviceId && list[m].deviceId !== "default" && list[m].deviceId !== "communications") {
            return list[m].deviceId;
          }
        }
      }
      // 3. Fallback to Windows default without erasing user preference
      return "";
    }).catch(function () {
      return "";
    });
  }

  function applySinkToElement(el) {
    if (!el || typeof el.setSinkId !== "function") return;
    if (!__audioCfg.audioOutputId && !__audioCfg.audioOutputLabel) return;
    resolveBrowserDeviceId("audiooutput", __audioCfg.audioOutputId, __audioCfg.audioOutputLabel).then(function (resolvedId) {
      var targetSink = resolvedId || "";
      el.setSinkId(targetSink).catch(function () {});
    });
  }

  window.__geminiApplyAudioSettings = function (cfg) {
    if (!cfg) return;
    __audioCfg.audioInputId = cfg.audioInputId || "";
    __audioCfg.audioInputLabel = cfg.audioInputLabel || "";
    __audioCfg.audioOutputId = cfg.audioOutputId || "";
    __audioCfg.audioOutputLabel = cfg.audioOutputLabel || "";
    if (typeof cfg.permScreen === "boolean") {
      __audioCfg.permScreen = cfg.permScreen ? "allow" : "deny";
    } else {
      __audioCfg.permScreen = cfg.permScreen || "ask";
    }
    var mediaEls = document.querySelectorAll("audio, video");
    for (var i = 0; i < mediaEls.length; i++) {
      applySinkToElement(mediaEls[i]);
    }
  };

  window.__geminiRefreshAudioDevices = function () {
    if (!navigator.mediaDevices || typeof navigator.mediaDevices.enumerateDevices !== "function") return;
    navigator.mediaDevices.enumerateDevices().then(function (devices) {
      var inputs = [];
      var outputs = [];
      var seenIn = {};
      var seenOut = {};
      for (var i = 0; i < devices.length; i++) {
        var d = devices[i];
        if (!d.deviceId || d.deviceId === "default" || d.deviceId === "communications") continue;
        if (d.kind === "audioinput" && !seenIn[d.deviceId]) {
          seenIn[d.deviceId] = true;
          inputs.push({ id: d.deviceId, label: d.label || ("Microfono " + (inputs.length + 1)) });
        } else if (d.kind === "audiooutput" && !seenOut[d.deviceId]) {
          seenOut[d.deviceId] = true;
          outputs.push({ id: d.deviceId, label: d.label || ("Altoparlante " + (outputs.length + 1)) });
        }
      }
      if (window.__TAURI__ && window.__TAURI__.core && window.__TAURI__.core.invoke) {
        window.__TAURI__.core.invoke("report_audio_devices", { inputs: inputs, outputs: outputs }).catch(function () {});
      }
    }).catch(function () {});
  };

  if (navigator.mediaDevices) {
    if (typeof navigator.mediaDevices.getUserMedia === "function") {
      var origGetUserMedia = navigator.mediaDevices.getUserMedia.bind(navigator.mediaDevices);
      navigator.mediaDevices.getUserMedia = function (constraints) {
        var hasPreferredInput = Boolean(__audioCfg.audioInputId || __audioCfg.audioInputLabel);
        var wantsAudio = Boolean(constraints && constraints.audio);
        var canOverride = wantsAudio && (
          constraints.audio === true ||
          (typeof constraints.audio === "object" && isUnsetOrDefaultDeviceConstraint(constraints.audio.deviceId))
        );

        if (wantsAudio && hasPreferredInput && canOverride) {
          return resolveBrowserDeviceId("audioinput", __audioCfg.audioInputId, __audioCfg.audioInputLabel).then(function (resolvedId) {
            if (resolvedId) {
              var next = buildAudioConstraintsWithDevice(constraints, resolvedId);
              return origGetUserMedia(next).catch(function () {
                return origGetUserMedia(constraints);
              }).then(function (stream) {
                window.__geminiRefreshAudioDevices();
                return stream;
              });
            }

            // Labels may be empty before the first permission grant in WebView2.
            // Open default stream once to unlock labels, then immediately switch to the preferred device.
            return origGetUserMedia(constraints).then(function (stream) {
              window.__geminiRefreshAudioDevices();
              return resolveBrowserDeviceId("audioinput", __audioCfg.audioInputId, __audioCfg.audioInputLabel).then(function (lateId) {
                if (!lateId) return stream;
                var tracks = typeof stream.getAudioTracks === "function" ? stream.getAudioTracks() : [];
                var activeId = tracks.length && typeof tracks[0].getSettings === "function" ? tracks[0].getSettings().deviceId : "";
                if (activeId && activeId === lateId) {
                  return stream;
                }
                var preferred = buildAudioConstraintsWithDevice(constraints, lateId);
                return origGetUserMedia(preferred).then(function (preferredStream) {
                  stopStreamTracks(stream);
                  return preferredStream;
                }).catch(function () {
                  return stream;
                });
              });
            });
          });
        }
        return origGetUserMedia(constraints).then(function (stream) {
          window.__geminiRefreshAudioDevices();
          return stream;
        });
      };
    }

    if (typeof navigator.mediaDevices.getDisplayMedia === "function") {
      var origGetDisplayMedia = navigator.mediaDevices.getDisplayMedia.bind(navigator.mediaDevices);
      navigator.mediaDevices.getDisplayMedia = function (constraints) {
        var mode = __audioCfg.permScreen || "ask";
        if (mode === "deny") {
          return Promise.reject(new DOMException("Condivisione schermo disabilitata nelle impostazioni", "NotAllowedError"));
        }
        if (mode === "allow") {
          return origGetDisplayMedia(constraints);
        }
        if (window.__TAURI__ && window.__TAURI__.core && window.__TAURI__.core.invoke) {
          return window.__TAURI__.core.invoke("request_screen_permission").then(function (allowed) {
            if (!allowed) {
              throw new DOMException("Condivisione schermo negata dall'utente", "NotAllowedError");
            }
            return origGetDisplayMedia(constraints);
          });
        }
        return Promise.reject(new DOMException("Condivisione schermo non autorizzata", "NotAllowedError"));
      };
    }

    if (typeof navigator.mediaDevices.addEventListener === "function") {
      navigator.mediaDevices.addEventListener("devicechange", window.__geminiRefreshAudioDevices);
    }
  }

  if (typeof HTMLMediaElement !== "undefined" && HTMLMediaElement.prototype.play) {
    var origPlay = HTMLMediaElement.prototype.play;
    HTMLMediaElement.prototype.play = function () {
      applySinkToElement(this);
      return origPlay.apply(this, arguments);
    };
  }

  // --- Phase 5: Local Ergonomic Shortcuts (Ctrl+Shift+P, Shift+Esc) ---
  window.addEventListener("keydown", function (e) {
    if (e.ctrlKey && e.shiftKey && !e.altKey && (e.code === "KeyP" || (e.key && e.key.toLowerCase() === "p"))) {
      e.preventDefault();
      if (window.__TAURI__ && window.__TAURI__.core && window.__TAURI__.core.invoke) {
        window.__TAURI__.core.invoke("win_toggle_always_on_top").catch(function () {});
      }
      return;
    }
    if (e.shiftKey && !e.ctrlKey && !e.altKey && e.key === "Escape") {
      e.preventDefault();
      if (window.__TAURI__ && window.__TAURI__.core && window.__TAURI__.core.invoke) {
        window.__TAURI__.core.invoke("win_hide_to_tray").catch(function () {});
      }
    }
  }, true);
})();
