# MEMORY - Gemini Desktop (Windows / Tauri v2)

## Scopo del Progetto
Creare un client desktop nativo per Windows 11 leggero, fluido e reattivo per **Google Gemini** (`https://gemini.google.com/app`), superando i limiti delle normali PWA e dell'app desktop ufficiale poco ottimizzata.

## Obiettivo Finale
Un'applicazione Windows chiamata **"Gemini Desktop"** basata su **Tauri v2 (Rust) + Edge WebView2** che si comporti come un **mini-browser dedicato (Site-Specific Browser potenziato)**:
* Visualizzazione a tutta finestra di `https://gemini.google.com/app` con solo le funzioni base essenziali (nessuna barra/UI extra invasiva).
* Sfrutta la sessione web consumer già autenticata (zero costi API, accesso completo a Gems, Canvas, Deep Research, Gemini Live, Workspace).
* Integrazione desktop reale: Quick Summon da qualsiasi app (`Ctrl+Alt+G`), residenza in System Tray con `Hide on Close`, Always-on-Top (`Ctrl+Shift+P`), avvio automatico, salvataggio posizione finestra e routing intelligente dei link esterni verso il browser predefinito.
* **Distribuzione & Aggiornamenti:** generazione di `.exe` + **installer Setup Windows** (NSIS `.exe` / `.msi` tramite `cargo tauri build`) e sistema di **auto-update tramite GitHub Releases** (`tauri-plugin-updater`, repo da creare in seguito).
* **Identità Visiva:** icona ufficiale di Gemini (stella/sparkle) per app, installer e System Tray.
* Nessun frontend locale da mantenere: solo backend Rust + `inject.js` leggero.

---

## Decisioni Architetturali Fissate
1. **Stack:** Tauri v2 (`tauri`, `opener`, `global-shortcut`, `single-instance`, `window-state`, `autostart`, `url`).
2. **Identità & Sessione:** User-Agent Edge Desktop Windows 11 pulito (senza `wv`) + `data_directory` isolata in `%LOCALAPPDATA%\GeminiDesktop\webview_data`.
3. **Navigazione & Popup:** gestire sia `on_navigation` sia `on_new_window` con whitelist domini Google; tutto il resto aperto nel browser di sistema.
4. **Drag & Drop:** impostare `dragDropEnabled: false` per lasciare gestire il drag-and-drop di immagini/PDF direttamente al DOM di Gemini.
5. **Sicurezza IPC:** esporre in `capabilities/default.json` solo `remote.urls: ["https://gemini.google.com/*"]` e solo i comandi `toggle_always_on_top` e `hide_window`.
6. **Scorciatoie sicure:** usare `Ctrl+Alt+G` (non `Alt+Space`) per Quick Summon e `Shift+Esc` (non `Esc`) per nascondere nella Tray.
7. **Auto-Updater GitHub:** integrare `tauri-plugin-updater` puntato alle GitHub Releases (`latest.json` + firma Ed25519); configurabile con placeholder fino alla creazione della repo GitHub.
8. **Icona:** usare l'icona ufficiale di Gemini generata da un sorgente ad alta risoluzione (`1024x1024` PNG o SVG) tramite `cargo tauri icon`.
9. **Audio Input/Output & Permessi (Impostazioni):** finestra Impostazioni dedicata (apribile da Tray / `Ctrl+,`) con toggle persistenti per permessi WebView2 (Microfono, Fotocamera, Clipboard, Notifiche) e selettore dispositivi Audio Input (Microfono) / Output (Altoparlanti/Cuffie) salvati localmente e applicati automaticamente.
10. **UI "Fancy style" & Sfondo Cornice (stile Zen Browser):**
    * **Toggle "Fancy style":** quando **attivo**, cornice su tutti e 4 i lati con angoli stondati sul viewport; quando **disattivo**, rimane solo il **bordo superiore**.
    * **Sfondo Cornice / Barra Superiore (selettore nelle Impostazioni):**
      * **Sistema:** segue automaticamente il tema chiaro/scuro di Windows.
      * **Chiaro / Scuro:** colori fissi chiaro o scuro.
      * **Colore piatto (HEX):** colore personalizzato tramite selettore HEX.
      * **Trasparenze:** **Acrylic**, **Mica**, **Mica Alt**, **Frosted Glass** e **Glass** (completamente trasparente con bordi leggermente ricalcati per renderli visibili).
    * **Sincronizzazione Bidirezionale Tema (Sito ↔ App):**
      * **Sito → App:** `MutationObserver` in `inject.js` rileva il cambio tema su Gemini (Sistema/Chiaro/Scuro) e aggiorna la cornice/barra dell'app.
      * **App → Sito:** cambiando tra Sistema/Chiaro/Scuro nelle Impostazioni dell'app, viene aggiornato di conseguenza anche il tema del sito Gemini.
11. **Gestione Download (Impostazioni):**
    * Opzione per scegliere tra **"Chiedi ogni volta il percorso"** (dialogo nativo Windows) oppure **"Percorso fisso"** (con selettore cartella).
    * **Default:** percorso fisso impostato su `Downloads\Gemini Desktop` (creata automaticamente se non esiste).
    * **Controlli Finestra Custom (stile Antigravity):** niente tasti classici Windows; 3 pulsanti compatti con icone minimali (`—`, `❐`, `✕`) e ampia hit-area cliccabile (`border-radius` arrotondato: hover grigio traslucido per minimizza/massimizza, pillola rossa arrotondata per chiudi).
    * **Pulsante Impostazioni (Ingranaggio ⚙):** posizionato subito a sinistra dei 3 controlli finestra, con lo stesso stile compatto/arrotondato, sempre visibile nella barra superiore indipendentemente dallo stato di "Fancy style".

---

## Piano Operativo (Cosa Fare)
- [ ] **1. Verifica Prerequisiti:** controllare presenza di Rust (`cargo`, `rustc`), Tauri CLI (`cargo-tauri`) e WebView2 SDK sull'ambiente Windows.
- [ ] **2. Inizializzazione Progetto:** creare la struttura `src-tauri/` (`Cargo.toml`, `tauri.conf.json`, `capabilities/default.json`, icone base).
- [ ] **3. Core Rust (`lib.rs`, `main.rs`, `commands.rs`, `tray.rs`):**
  - Configurare `single-instance`, `window-state`, `autostart`, `opener`, `global-shortcut`.
  - Creare finestra principale con URL remoto `https://gemini.google.com/app`, UA desktop e `data_directory` persistente.
  - Implementare `CloseRequested` -> `hide()`, System Tray menu completo e Always-on-Top con titolo dinamico (`Gemini [Pinned]`).
  - Implementare `on_navigation`, `on_new_window` e `on_download` (verso `Downloads`).
  - Gestire permessi WebView2 (microfono/clipboard) e `drag_drop_enabled(false)`.
- [ ] **4. Script Client-Side (`inject.js`):**
  - CSS Ultrawide resiliente (senza classi minificate).
  - Scorciatoie (`Ctrl+N` smart, `Ctrl+Shift+P`, `Shift+Esc`, `Ctrl+Shift+C`, `F5`/`Ctrl+R`, Zoom `Ctrl +/-/0`).
  - Funzione helper per auto-focus sull'input di Gemini al richiamo rapido.
- [ ] **5. Build & Verifica sul Campo:**
  - Compilare con `cargo tauri build` (o `cargo check` / `cargo tauri dev` prima).
  - Testare: login Google + persistenza sessione, Drag & Drop file, link esterni, Quick Summon con auto-focus, Single Instance dalla Tray, Always-on-Top.

## Repository GitHub
- **URL:** `https://github.com/riccardo-bettini/gemini-desktop.git`
- **Updater endpoint (GitHub Releases):** `https://github.com/riccardo-bettini/gemini-desktop/releases/latest/download/latest.json`
