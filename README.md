# MiniVI

**MiniVI** is an experimental **Xbox Series** (**Scarlett** / **GDK**) Windows compatibility layer tuned for **8 GB VRAM** GPUs and **16–32 GB system RAM** hosts. Rebased onto [trustno1-coder/VIctory-NVIDIA](https://github.com/trustno1-coder/VIctory-NVIDIA) (`foxhound` base, commit `0cef07e`), MiniVI combines upstream CPU/texqueue speedups, NVIDIA DLSS Super Resolution, 2x–6x DLSS / FSR 3 Frame Generation, the `F1` settings menu, and the `F3` telemetry overlay with strict DXGI VRAM governance, level-by-level reserved mip streaming, title hang-watchdog disarmament, and BVH traversal fixes.

> **Strictly Clean-Room / Source-Only Repository:** Zero game executables, asset archives, keys, screenshots, or binary artifacts are stored here. Users supply their own legally owned runtime executable and data directory locally. Automated `cargo test -p xtask` policy checks block leaked binaries or prohibited strings on every commit. See [docs/asset-policy.md](docs/asset-policy.md).

---

## Architecture & Component Status

| Component | Workspace Crate | Status | Implementation Scope |
|---|---|---|---|
| PE32+ Image & Relocation Loader | `victory-loader`, `victory-pe` | ✅ Working | Parses `PE32+` headers, resolves delayed/static `imports`, patches `IAT`, sets up `TLS` callbacks, applies relocations, and disarms the 1.0.2.1 hang watchdog (`VICTORY_NO_WATCHDOG=1`) |
| Console Runtime & OS HLE | `victory-hle` | ✅ Working | Implements `kernelx` virtual/placeholder memory (`XMemVirtualAlloc`), `XGameRuntime`, sync primitives, `GameInput` + focused-window mouse/IME support, and `Bink` video hooks |
| `d3d12_xs` to Host `D3D12` Backend | `victory-gpu` | ✅ Working | Translates `d3d12_xs` command lists (`VICTORY_THIN=1`, `VICTORY_JOIN_PARTS=8`), bindless heaps, pooled readbacks, `CreateReservedResource` mip tiling, Streamline DLSS / FSR 3 FG, `F1` menu, and `F3` stats overlay |
| Texture Formats & `BCPack` | `victory-formats` | ✅ Working | Converts console texture swizzles and decodes `BCPack` blocks, paired with GPU memory compare (`VICTORY_WIDE_BACK=1`) |
| `RDNA2` -> `DXIL` Shader Translator | `victory-shader` | ✅ Working | Decodes GFX10 wave64/wave32 microcode, structurizes control flow, restores `-1` BVH instance/procedural returns, allowlists validated `group=64` culling & volumetric water kernels, and supports early depth (`VICTORY_EARLY_DEPTH=1`) + NaN scrubbing (`VICTORY_NAN_SCRUB=1`) |
| Telemetry & Clean-Room Policy | `victory`, `xtask` | ✅ Working | Offline `victory shaders` cache builder, `F3` FPS/VRAM telemetry overlay, and `cargo test -p xtask` source policy checks |
NVIDIA 2060 TESTED : 5 FPS ingame, 30 FPS cutscene (ancien repère ; objectif actuel : ~30 FPS au menu, voir le journal ci-dessous).

---

## Journal des modifications, corrections et tests (build cible `b99f876b74d4a77f`)

> À partir de maintenant, **toute modification est poussée** sur `https://github.com/NexusSAI/S3-VIctoryF` (`main`). Le dossier local `E:\S3R-VI` a été initialisé en git, synchronisé sur `origin/main` (`8747b9d`) puis poussé : premier commit `2a92d99` (« Sync full VIctory source tree and current build fixes »), puis ce commit pour le README.

### Commande de référence

```powershell
.\scripts\play-minivi.ps1 -Exe 'E:\GTA6.Xbox.v1.0.2.1\game_scarlett_master.exe' -Preset balanced-720p -Dlss quality -NoSmoothMotion -FrameGen off
```

`-NoSmoothMotion` et `-FrameGen off` sont obligatoires pour mesurer les FPS : aucune image interpolée, aucun faux frame. DLSS Super Resolution reste actif en `quality` ; DLSS-G est désactivé sur RTX 2060.

### Corrections appliquées

- **Discord Rich Presence** (`apps/victory/src/discord.rs`, `main.rs`, `play.rs`) : présence « Playing Grand Theft Auto VI » / profil Series S ou X, démarrée avant le run et effacée à la fermeture. Activée par `VICTORY_DISCORD_APP_ID=1576668277307088976` (variable conservée dans l'allowlist du launcher).
- **Titre de fenêtre / barre des tâches** (`crates/victory-gpu/src/host.rs`) : `Americas | VIctory-NVIDIA en S3R | MiniVIctory-NVIDIA`. Logs horodatés dans `%LOCALAPPDATA%\victory\logs` (les dix plus récents sont conservés).
- **Montages de périphériques `platform:` / `common:`** (`apps/victory/src/run.rs`) : traduction des schémas `platform`, `platformcrc`, `common`, `commoncrc` vers un cache mounting correct. Résultat observé : `missing=0` sur les imports.
- **Pipeline depth-bounds** (`crates/victory-gpu/src/pipeline/host.rs`) : le test `depth_bounds_pipeline_loads_and_filters_draws` utilise désormais une signature racine `direct_indexed`, cohérente avec la production. Les flags SM 6.6 de production sont conservés (`D3D_SHADER_MODEL_6_6`).
- **Table virtuelle de file d'attente** (`crates/victory-gpu/src/queue.rs`) : correction du décalage des slots `0xb8`/`0xc0` (suspend/resume). Ce build appelle suspend à l'ancien slot ; le décaler laissait l'appel sur le stub `missing()` et produisait un faux avertissement `slot=0xb8` à la fermeture. Test unitaire ajouté (`assert_eq!(new[23], suspend)`).
- **Points de rupture spécifiques au build** (`crates/victory-loader/src/hooks.rs`, `crash.rs`) : suppression du gestionnaire dupliqué `0x22106e0` et du contournement large des breakpoints du titre. Seuls les patchs ciblés, conditionnés au hash `b99f876b74d4a77f`, restent actifs. Démarrage observé : `exceptions=0`.
- **Launcher** (`scripts/play-minivi.ps1`) : syntaxe PowerShell validée, bug du plafond de textures corrigé, proxy de present Streamline activé pour les exécutions DLSS-only (`VICTORY_STREAMLINE_PRESENT=1` dans les logs). Nouveaux commutateurs de mesure : `-NoSmoothMotion`, `-FrameGen off`.
- **Diagnostic de composition à deux plans** (`crates/victory-gpu/src/queue.rs`, `compose.rs`, `host.rs`) : `VICTORY_COMPOSE` fonctionne désormais dans les deux chemins de present (direct et `behind`). Valeurs : `base` = plan scène, `overlay` = plan interface, défaut = `both`. Le défaut est conservé : l'utilisateur a confirmé que `base` et `overlay` seuls donnent une image noire, seul `both` affiche l'image. Log des rectangles source : `base=Some([0, 0, 1920, 1080])`, `over=Some([0, 0, 3840, 2160])`.
- **Switches MiniVI connus comme bons** : `VICTORY_RELAY=2`, `VICTORY_RELAY_COPY=1`, `VICTORY_CARD_STEPS=2`, `VICTORY_THIN=1`, `VICTORY_JOIN_PARTS=8`, `VICTORY_WIDE_BACK=1`.
- **Switches volontairement exclus** (mesurés ou jugés non sûrs) : petites valeurs de `VICTORY_PIPELINE_WAIT_MS`, `VICTORY_SKIP_PIPELINES`, `VICTORY_COPY_MODE=plain|none`, `VICTORY_RELAY=1`, `VICTORY_LAND=0`, `VICTORY_CARD_ROOM_FOR_BUFFERS=0`, `VICTORY_EXACT_BACK=0`, `VICTORY_WC_BAR=1`, `VICTORY_SEND_CHANGED=1`, `VICTORY_LATE_WAIT_LISTS<256`, `VICTORY_PORT_CONSTANTS=1`, `VICTORY_SHADER_LOOP_LIMIT`.
- **Image model** : candidat A `im.exe.109628688.bin` (SHA-256 `4afc9e2ab98fd809f10531ec9aa201d2fdbfa5c5077fb1454fa7e6b9648f72cc`) conservé actif ; le parseur accepte aussi le candidat B `im.exe.109643312.bin` (SHA-256 `af932a33b72753cf0a2c2a8a37e1876439ab021957d83797bac6b04f22a435cc`). Pour un A/B contrôlé, forcer `$env:VICTORY_CACHE_DIR = 'C:\Users\jerem\AppData\Local\victory\cache'` car `victory.toml` pointe sinon vers `E:\victory-data\cache`.

### Tests exécutés

- `cargo.exe build --locked --profile diag -p victory --features diagnostics` : OK après toutes les modifications.
- `cargo.exe test --locked -p victory-gpu` : **432 réussis, 0 échec, 35 ignorés**.
- `cargo.exe test --locked -p victory-gpu --features diagnostics` : **477 réussis, 1 test de timing flaky** (le test « watch », réussi isolément), 35 ignorés.
- Vérification manuelle de sortie normale : plus d'avertissement `method not implemented object="command queue" slot=0xb8`, aucune nouvelle panne de breakpoint.
- Log RTX 2060 : `dlss=true framegen=false mode="quality" preset=0`, `VICTORY_FRAME_INTERVAL_MS=33` (plafond 30 FPS).
- Present Streamline confirmé : `our swap chain is Streamline's proxy ... VICTORY_STREAMLINE_PRESENT=1`.

### Mesures de performance / état ouvert

- Le menu chargé demande une intervention humaine : la mesure automatique ne peut pas y accéder seule. Les A/B suivants restent à faire remonter par l'utilisateur (ligne `x.x fps, xxx ms/frame`) :
  - `VICTORY_LAND_THREADS=8`
  - `VICTORY_PLACED_ORDER=1;VICTORY_FETCH_CHECK=1`
  - `VICTORY_TEXTURE_ROOM_PERCENT=80`
  - `-Dlss balanced`
- Référence au menu (stable, sans faux frames) : **3.9 fps, 253.6 ms/frame**, dont `154.4 ms` en préparation (`32.3 ms` copies / `70.2 MB`, `0.7 ms` textures / `8.5 MB`), `74.3 ms` sur le GPU, `111.7 ms` en copy-back (`26.8 MB`), `4736` draws/frame, `314` draws sans pipeline hôte, `592` indirect.
- Composition `overlay` seule (diagnostic, pas une configuration valide) : `2.2 fps, 447.7 ms/frame`, `110.2 ms` GPU, `158.9 ms` copy-back / `38.0 MB`.
- Avertissement connu encore présent : `host view heap capped at 1000000; views past it read a null slot count=1245184`. Aucun épuisement dynamique de slot trouvé.
- Objectif ~30 FPS : il faudrait environ **7,6×** de gain sur `253.6 ms/frame`. Aucun toggle unique sûr n'a été identifié ; seules les améliorations mesurées seront intégrées.

---

## Frame Generation & Upscaling Support

| GPU Tier | Upscaling | Frame Generation | Notes |
|---|---|---|---|
| GeForce RTX 40 / 50 | DLSS Super Resolution (`quality`/`balanced`/`performance`/`dlaa`) | **DLSS Frame Generation** (`2x` on RTX 40, up to `6x` on RTX 50) | Run `.\scripts\get-nvidia-sdks.ps1` or `.\Get-NVIDIA-DLSS.cmd` once to fetch NVIDIA's runtime DLLs (`nvidia-sdk\`, git-ignored) |
| GeForce RTX 20 / 30 | DLSS Super Resolution | **AMD FSR 3 Frame Generation** (`2x`) | Run `.\scripts\get-amd-fsr.ps1` / `victory get-fsr` (or optional MFG Unlocker via `F1`) |
| AMD Radeon / Other | Title upscaler (`VICTORY_UPSCALER=6`) | **AMD FSR 3 Frame Generation** (`2x`, Series S profile) | Use `scripts\play-minivi.ps1 -Amd` |

- Press **`F1`** in-game for the live settings menu (DLSS mode/preset, Frame Generation toggle & multiplier, console profile, water-light mode, saved to `victory-settings.txt`).
- Press **`F3`** in-game for the FPS, frame-time, draw count, CPU/GPU timing, RAM, and VRAM panel.
- On **Windows 10**, Shader Model 6.6 requires the D3D12 Agility SDK (`.\scripts\get-d3d12.ps1` or `victory get-d3d12`).

---

## 8 GB VRAM / 16–32 GB RAM Hardening (MiniVI Layer)

- **Reserved Mip Streaming & Reclaim (`tiles.rs`, `texture.rs`, `resource.rs`):** Enables `VICTORY_LEVELS_ON_DEMAND=1`, `VICTORY_LEVELS_ALL=1`, `VICTORY_LEVELS_MAX_DIM`, `VICTORY_LEVELS_RECLAIM=1` (returning unheld standard tiles via `retire`), `256 KiB` tile floor on `<= 9 GiB` GPUs, and optional `VICTORY_TEXTURE_MIP_DROP`.
- **VRAM-Scaled Headroom (`resource.rs`, `memory.rs`, `shadow.rs`):** Caps reserved render-target headroom at `<= budget / 4` on `<= 9 GiB` cards while preserving upstream settle decay (`targets_seen`/`targets_kept`), scales address-indexed RT/BVH page limits (`most_pages_for`, `spare_pages_for`, `VICTORY_BVH_FAULTS_ALL`), and scales card-memory shadow budgets (`memory_card_budget`).
- **Bounded Host Pools & RAM Pressure Trimming (`host.rs`, `list.rs`, `shadow.rs`, `texback.rs`):** Adds bounded `ReadbackPool` (`VICTORY_READBACK_POOL=1`, `VICTORY_READBACK_POOL_MB=64`), RAM-aware CPU snapshot pooling (`snapshot_pool_bytes`, `trim_snapshot_pool`), and idle command-list pool trimming (`trim_on_pressure`, `VICTORY_LIST_POOL_MOST`) under `residency::pressured()`.
- **Watchdog & Shader Completeness (`victory-loader`, `victory-shader`):** Disarms the title hang watchdog (`VICTORY_NO_WATCHDOG=1`), preserves full hair/lighting/world shader coverage alongside upstream `VICTORY_EARLY_DEPTH=1`, `VICTORY_AMBIENT_SPECULAR=1`, and `VICTORY_LEAVE_OUT`, fixes `-1` BVH instance/procedural returns, and allowlists 6 validated `group=64` culling and volumetric water compute kernels for wave32.
---

## Quick Start (Windows 10/11 x64)

### Build
```powershell
# Build diagnostic standard (depuis E:\S3R-VI) :
cargo.exe build --locked --profile diag -p victory
# Capture / diagnostics (nécessite le feature) :
cargo.exe build --locked --profile diag -p victory --features diagnostics
# Or release:
cargo.exe build --locked --release -p victory
# Tests (voir le journal ci-dessus pour les résultats) :
cargo.exe test --locked -p victory-gpu
cargo.exe test --locked -p victory-gpu --features diagnostics
# Optional Windows 10 Agility SDK + NVIDIA DLSS / AMD FSR3 DLLs:
.\scripts\get-nvidia-sdks.ps1
```

### Pre-Warm Shaders & Launch
> [!TIP]
> Pre-warm offline with the exact shader-affecting switches (`VICTORY_EARLY_DEPTH=1` and `VICTORY_NAN_SCRUB=1` for standard presets; add `VICTORY_FIRSTLANE_OWN=1` for Ray Tracing) so runtime launches hit the cache 100%.

```powershell
$env:VICTORY_EARLY_DEPTH = '1'
$env:VICTORY_NAN_SCRUB = '1'
.\target\diag\victory.exe shaders D:\Path\To\YourDump

# Launch 720p Series S + DLSS Quality, mesure sans faux frames :
.\scripts\play-minivi.ps1 -Exe 'D:\Path\To\YourDump\game.exe' -Preset balanced-720p -Dlss quality -NoSmoothMotion -FrameGen off
# (ajouter -FrameGen 2x uniquement pour tester DLSS FG, jamais pour valider les FPS)
```

---

## Credits

Built on [trustno1-coder/VIctory-NVIDIA](https://github.com/trustno1-coder/VIctory-NVIDIA), which itself builds on [readmet3xt-lab/foxhound](https://github.com/readmet3xt-lab/foxhound), [Marvisak/VIctory](https://github.com/Marvisak/VIctory), [fxceless/victory-fork](https://github.com/fxceless/victory-fork), [codec-d/cool_fox](https://github.com/codec-d/cool_fox), [avatarmanz/VIctory-7900XTX](https://github.com/avatarmanz/VIctory-7900XTX), [Belobug/VIctory-Belobug-AMD](https://github.com/Belobug/VIctory-Belobug-AMD), and [DexNom/VIctory](https://github.com/DexNom/VIctory).

## License

GPL-3.0-or-later, matching `VIctory`, `foxhound`, and `VIctory-NVIDIA`. See [LICENSE](LICENSE) and [docs/asset-policy.md](docs/asset-policy.md).
