# Proposta Architetturale Ideale: Gemini Desktop (Tauri v2)

## 1. Filosofia e Obiettivi Realistici
* **Approccio:** Site-Specific Browser (SSB) nativo per Windows 11 in **Rust + Tauri v2**, appoggiato al runtime **Microsoft Edge WebView2** già presente nel sistema (nessun Node.js, nessun bundler frontend).
* **Zero costi e parità di funzioni:** carica direttamente `https://gemini.google.com/app`, mantenendo intatti Canvas, Gems, Deep Research, Gemini Live, allegati e integrazione Google Workspace.
* **Impronta sulle risorse:** ~10–15 MB per il processo Rust, ~250–500 MB per WebView2 durante l'uso attivo (in linea con una singola tab di Edge, ma isolato da estensioni e altre schede).

---

## 2. Architettura a Strati

```text
+-----------------------------------------------------------------------+
|                           WINDOWS 11 OS                               |
|  [Global Hotkey: Ctrl+Alt+G]  [System Tray]  [Autostart]  [Downloads] |
+-----------------------------------+-----------------------------------+
                                    |
                                    v
+-----------------------------------------------------------------------+
|                      TAURI v2 CORE (RUST)                             |
|  1. Single Instance Guard   -> Evita doppie istanze e lock WebView2   |
|  2. Window State & Lifecycle-> Posizione/size salvati, Hide-on-Close  |
|  3. Navigation & Popup Guard-> on_navigation + on_new_window (OAuth)  |
|  4. Download & File Handler -> Salvataggio in %USERPROFILE%\Downloads |
|  5. Minimal IPC Bridge      -> Solo toggle_always_on_top e hide_window|
+-----------------------------------+-----------------------------------+
                                    |
                                    v
+-----------------------------------------------------------------------+
|                  EDGE WEBVIEW2 RUNTIME (CHROMIUM)                     |
|  - UA Edge Desktop Windows 11 (senza tag "wv" per OAuth Google)       |
|  - data_directory isolata (%LOCALAPPDATA%\GeminiDesktop\webview_data) |
|  - dragDropEnabled: false (Drag & Drop nativo HTML5 nella chat)       |
|  - Permessi Web: Microfono (Gemini Live/Voce) + Clipboard             |
|  - Initialization Script (inject.js): Ultrawide CSS + Hotkey locali   |
+-----------------------------------------------------------------------+
```

---

## 3. Specifiche dei Componenti Chiave

### A. Ciclo di Vita, Single Instance e Quick Summon
* **`tauri-plugin-single-instance`:** se l'utente rilancia l'eseguibile mentre l'app è nella System Tray, la nuova istanza si chiude subito e porta in primo piano la finestra esistente (evitando crash per lock su `webview_data`).
* **Global Hotkey (`Ctrl + Alt + G` o `Alt + Shift + Space`):**
  * Evita `Alt + Space` (riservato da Windows e usato da PowerToys/Launcher).
  * Registrazione *non bloccante* (se la hotkey è occupata da un'altra app, logga un warning invece di andare in panic).
  * **Auto-focus intelligente:** quando la hotkey mostra la finestra, esegue un `eval` JS per mettere subito il cursore nella casella di testo di Gemini (`rich-textarea` / `[contenteditable="true"]`).
* **System Tray & `Hide on Close`:**
  * Clic sinistro sulla Tray: toggle mostra/nascondi + focus.
  * Tasto `X` sulla finestra: `window.hide()` invece di chiudere il processo.
  * Menu Tray: *Mostra/Nascondi*, *Nuova Chat*, *Sempre in primo piano* (checkable), *Ricarica pagina*, *Avvia con Windows* (checkable via `tauri-plugin-autostart`), *Esci*.
* **Persistenza finestra (`tauri-plugin-window-state`):** ricorda dimensioni, posizione e stato massimizzato tra i riavvii.
* **Always-on-Top (`Ctrl + Shift + P`):** attiva/disattiva `set_always_on_top` e aggiorna il titolo della finestra (`"Gemini"` ↔ `"Gemini [Pinned]"`).

### B. Autenticazione, Routing e Popup (`on_navigation` + `on_new_window`)
* **User-Agent & Profilo:** User-Agent pulito di Microsoft Edge Desktop su Windows 11 + `data_directory` dedicata in `%LOCALAPPDATA%\GeminiDesktop\webview_data`.
* **Gestione completa di navigazione e popup:**
  * Intercettare **sia `on_navigation` sia `on_new_window`** (necessario per popup OAuth, selettore account, selettore Drive e link `target="_blank"`).
  * **Whitelist interna (domini consentiti nella WebView):**
    * `gemini.google.com`
    * `accounts.google.com`, `accounts.youtube.com`, `myaccount.google.com`, `ogs.google.com`
    * `consent.google.com`, `apis.google.com`
    * `drive.google.com`, `docs.google.com`
    * `*.gstatic.com`, `*.googleusercontent.com`, `*.googlevideo.com`
  * **Tutto il resto:** bloccato nella WebView e aperto nel browser predefinito di Windows tramite `tauri-plugin-opener`.

### C. File, Media, Download e Appunti
* **Drag & Drop nativo (`dragDropEnabled: false`):** disabilita l'intercettazione Tauri in `tauri.conf.json`, permettendo di trascinare PDF, codice e immagini direttamente nella chat di Gemini.
* **Download (`on_download`):** gestisce lo scaricamento di immagini generate o file da Canvas salvandoli nella cartella `Downloads` di sistema.
* **Permessi Hardware:** abilitare la gestione permessi WebView2 per **microfono** (dettatura e Gemini Live) e **clipboard** (incolla screenshot via `Win+Shift+S` → `Ctrl+V`).

### D. Payload Client-Side (`inject.js`) & Sicurezza IPC
* **Sicurezza IPC (`capabilities/default.json`):**
  * Esporre i comandi Tauri **solo** all'origine `"https://gemini.google.com/*"` tramite `remote.urls`.
  * Esporre unicamente comandi innocui: `toggle_always_on_top` e `hide_window`.
* **Funzioni in `inject.js`:**
  1. **Layout Ultrawide (CSS resiliente):** allarga i contenitori principali (`chat-window`, `infinite-scroller`, area input) fino al `90%` / `1400px` max su schermi larghi, senza dipendere da classi minificate.
  2. **Scorciatoie locali:**
     * `Ctrl + N`: cerca e clicca il pulsante "Nuova chat" nel DOM; solo se non lo trova fa fallback su `window.location.href = 'https://gemini.google.com/app'`.
     * `Ctrl + Shift + P`: invoca `toggle_always_on_top`.
     * `Shift + Esc`: invoca `hide_window` (non `Esc` semplice, per non rompere i modali di Gemini).
     * `Ctrl + Shift + C`: intercetta con `preventDefault()` (evitando l'apertura dei DevTools) e copia negli appunti l'ultima risposta del modello.
     * `F5` / `Ctrl + R`: ricarica la pagina corrente.
     * `Ctrl + +` / `Ctrl + -` / `Ctrl + 0`: zoom fluido della UI.

---

## 4. Struttura del Progetto

```text
gemini-desktop/
├── src-tauri/
│   ├── capabilities/
│   │   └── default.json       # Permessi granulari + remote.urls ristretto
│   ├── icons/                 # icon.ico, 32x32.png, 128x128.png, tray.png
│   ├── src/
│   │   ├── inject.js          # CSS Ultrawide + scorciatoie + helper auto-focus
│   │   ├── commands.rs        # Comandi IPC minimali (toggle_always_on_top, hide_window)
│   │   ├── tray.rs            # Costruzione e gestione menu System Tray
│   │   ├── lib.rs             # Setup Tauri, plugins, window, navigation/popup guard
│   │   └── main.rs            # Entry point Windows
│   ├── Cargo.toml
│   └── tauri.conf.json        # withGlobalTauri: true, dragDropEnabled: false
└── README.md
```

### Dipendenze `Cargo.toml`
```toml
[dependencies]
tauri = { version = "2", features = ["tray-icon"] }
tauri-plugin-opener = "2"
tauri-plugin-global-shortcut = "2"
tauri-plugin-single-instance = "2"
tauri-plugin-window-state = "2"
tauri-plugin-autostart = "2"
serde = { version = "1", features = ["derive"] }
serde_json = "1"
url = "2"
```

### Capabilities `src-tauri/capabilities/default.json`
```json
{
  "$schema": "../gen/schemas/desktop-schema.json",
  "identifier": "default",
  "description": "Permessi minimali per Gemini Desktop",
  "windows": ["main"],
  "remote": {
    "urls": ["https://gemini.google.com/*"]
  },
  "permissions": [
    "core:default",
    "core:window:allow-show",
    "core:window:allow-hide",
    "core:window:allow-set-focus",
    "core:window:allow-set-always-on-top",
    "core:window:allow-set-title",
    "opener:default",
    "global-shortcut:default",
    "autostart:default",
    "window-state:default"
  ]
}
```
