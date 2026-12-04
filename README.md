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
.\scripts\play-minivi.ps1 -Exe 'E:\Game.exe' -Preset balanced-720p -Dlss quality -NoSmoothMotion -FrameGen off
```

`-NoSmoothMotion` et `-FrameGen off` sont obligatoires pour mesurer les FPS : aucune image interpolée, aucun faux frame. DLSS Super Resolution reste actif en `quality` ; DLSS-G est désactivé sur RTX 2060.

### Corrections appliquées

- **Discord Rich Presence** (`apps/victory/src/discord.rs`, `main.rs`, `play.rs`) : présence « Playing VIctory » / profil Series S ou X, démarrée avant le run et effacée à la fermeture. Activée par `VICTORY_DISCORD_APP_ID=1576668277307088976` (variable conservée dans l'allowlist du launcher).
- **Titre de fenêtre / barre des tâches** (`crates/victory-gpu/src/host.rs`) : `S3R | MiniVIctory-NVIDIA`. Logs horodatés dans `%LOCALAPPDATA%\victory\logs` (les dix plus récents sont conservés).
- **Montages de périphériques `platform:` / `common:`** (`apps/victory/src/run.rs`) : traduction des schémas `platform`, `platformcrc`, `common`, `commoncrc` vers un cache mounting correct. Résultat observé : `missing=0` sur les imports.
- **Pipeline depth-bounds** (`crates/victory-gpu/src/pipeline/host.rs`) : le test `depth_bounds_pipeline_loads_and_filters_draws` utilise désormais une signature racine `direct_indexed`, cohérente avec la production. Les flags SM 6.6 de production sont conservés (`D3D_SHADER_MODEL_6_6`).
- **Table virtuelle de file d'attente** (`crates/victory-gpu/src/queue.rs`) : correction du décalage des slots `0xb8`/`0xc0` (suspend/resume). Ce build appelle suspend à l'ancien slot ; le décaler laissait l'appel sur le stub `missing()` et produisait un faux avertissement `slot=0xb8` à la fermeture. Test unitaire ajouté (`assert_eq!(new[23], suspend)`).
- **Points de rupture spécifiques au build** (`crates/victory-loader/src/hooks.rs`, `crash.rs`) : suppression du gestionnaire dupliqué `0x22106e0` et du contournement large des breakpoints du titre. Seuls les patchs ciblés, conditionnés au hash `b99f876b74d4a77f`, restent actifs. Démarrage observé : `exceptions=0`.
- **Launcher** (`scripts/play-minivi.ps1`) : syntaxe PowerShell validée, bug du plafond de textures corrigé, proxy de present Streamline activé pour les exécutions DLSS-only (`VICTORY_STREAMLINE_PRESENT=1` dans les logs). Nouveaux commutateurs de mesure : `-NoSmoothMotion`, `-FrameGen off`.
- **Diagnostic de composition à deux plans** (`crates/victory-gpu/src/queue.rs`, `compose.rs`, `host.rs`) : `VICTORY_COMPOSE` fonctionne désormais dans les deux chemins de present (direct et `behind`). Valeurs : `base` = plan scène, `overlay` = plan interface, défaut = `both`. Le défaut est conservé : l'utilisateur a confirmé que `base` et `overlay` seuls donnent une image noire, seul `both` affiche l'image. Log des rectangles source : `base=Some([0, 0, 1920, 1080])`, `over=Some([0, 0, 3840, 2160])`.
- **Switches MiniVI connus comme bons** : `VICTORY_RELAY=2`, `VICTORY_RELAY_COPY=1`, `VICTORY_CARD_STEPS=2`, `VICTORY_THIN=1`, `VICTORY_JOIN_PARTS=8`, `VICTORY_WIDE_BACK=1`.
- **Switches volontairement exclus** (mesurés ou jugés non sûrs) : petites valeurs de `VICTORY_PIPELINE_WAIT_MS`, `VICTORY_SKIP_PIPELINES`, `VICTORY_COPY_MODE=plain|none`, `VICTORY_RELAY=1`, `VICTORY_LAND=0`, `VICTORY_CARD_ROOM_FOR_BUFFERS=0`, `VICTORY_EXACT_BACK=0`, `VICTORY_WC_BAR=1`, `VICTORY_SEND_CHANGED=1`, `VICTORY_LATE_WAIT_LISTS<256`, `VICTORY_PORT_CONSTANTS=1`, `VICTORY_SHADER_LOOP_LIMIT`.
- **Image model** : candidat A `im.exe.109628688.bin` (SHA-256 `4afc9e2ab98fd809f10531ec9aa201d2fdbfa5c5077fb1454fa7e6b9648f72cc`) conservé actif ; le parseur accepte aussi le candidat B `im.exe.109643312.bin` (SHA-256 `af932a33b72753cf0a2c2a8a37e1876439ab021957d83797bac6b04f22a435cc`). Pour un A/B contrôlé, forcer `$env:VICTORY_CACHE_DIR = 'C:\Users\jerem\AppData\Local\victory\cache'` car `victory.toml` pointe sinon vers `E:\victory-data\cache`.

### Touches et manettes (`victory-input.toml`)

- Nouveau fichier `victory-input.toml` (racine du dépôt), lu une fois au démarrage. `VICTORY_INPUT_CONFIG=<chemin>` en choisit un autre ; fichier absent = défauts WASD intégrés, fichier illisible = défauts + avertissement.
- `preset = "wasd"` (anglais) ou `preset = "azerty"` (ZQSD : `Z` haut, `Q` gauche, `S` bas, `D` droite). Le préréglage AZERTY déplace aussi l'épaule gauche sur `A` et la gâchette gauche sur `W`, puisque `Z` et `Q` servent au déplacement.
- Table `[keyboard.buttons]` : les quatorze boutons du pad simulé (`menu`, `view`, `a`, `b`, `x`, `y`, `up`, `down`, `left`, `right`, `left_shoulder`, `right_shoulder`, `left_stick`, `right_stick`).
- Tables `[keyboard.triggers]` (`left`, `right`) et `[keyboard.sticks]` (huit directions) : gâchettes et axes du pad simulé. `"none"` désactive une action ; une touche peut être liée à plusieurs actions.
- `[gamepad.buttons]` : correspondance **bouton XInput hôte → bouton du titre** (identité par défaut, `"none"` pour neutraliser). `[gamepad]` ajoute `swap_sticks`, `swap_triggers` et les quatre inversions d'axe.
- Les noms de touches acceptés sont ceux de `VICTORY_KEYS` : lettre/chiffre, `F1`–`F24`, `Enter`, `Esc`, `Tab`, `Back`, `Space`, `Up`, `Down`, `Left`, `Right`, `Home`, `End`, `PageUp`, `PageDown`, `Insert`, `Delete`.

### Tests exécutés

- `cargo.exe build --locked --profile diag -p victory --features diagnostics` : OK après toutes les modifications.
- `cargo.exe test --locked -p victory-gpu` : **432 réussis, 0 échec, 35 ignorés**.
- `cargo.exe test --locked -p victory-gpu --features diagnostics` : **477 réussis, 1 test de timing flaky** (le test « watch », réussi isolément), 35 ignorés.
- Vérification manuelle de sortie normale : plus d'avertissement `method not implemented object="command queue" slot=0xb8`, aucune nouvelle panne de breakpoint.
- Log RTX 2060 : `dlss=true framegen=false mode="quality" preset=0`, `VICTORY_FRAME_INTERVAL_MS=33` (plafond 30 FPS).
- Present Streamline confirmé : `our swap chain is Streamline's proxy ... VICTORY_STREAMLINE_PRESENT=1`.

### Mesures de performance / état ouvert

- Le menu chargé demande une intervention humaine : la mesure automatique ne peut pas y accéder seule. Les A/B ont été remontés par l'utilisateur (ligne `x.x fps, xxx ms/frame`) et comparés ci-dessous.
- Référence au menu (stable, sans faux frames) : **3.9 fps, 253.6 ms/frame**, dont `154.4 ms` en préparation (`32.3 ms` copies / `70.2 MB`, `0.7 ms` textures / `8.5 MB`), `74.3 ms` sur le GPU, `111.7 ms` en copy-back (`26.8 MB`), `4736` draws/frame, `314` draws sans pipeline hôte, `592` indirect.

#### Résultats A/B du 2026-12-02 (médiane des échantillons chargés, sans faux frames)

Les scènes ne sont pas strictement identiques d'un lancement à l'autre (`1062` à `6233` draws/frame, `3.7` à `6.4 GB` de textures uploadées) : seules les différences de mécanisme mesurées dans les logs sont retenues, pas les écarts bruts de FPS.

| Essai | Réglage | fps / ms (médiane) | Copy-back | Verdict |
|---|---|---|---|---|
| Référence | `balanced-720p`, DLSS `quality` | `8.8 fps / 114.8 ms` (fin de run `6.0 / 167.8`) | `13.6 ms / 3.0 MB` | Référence |
| A | `VICTORY_LAND_THREADS=8` | `4.4 fps / 228.6 ms` (`4.4 / 227.5` à 4k draws, n=202) | `78.2 ms` | **Rejeté** : le land passe de `0.00 ms` à `36.52 ms` « more » ; 8 threads dégradent le landing |
| B | `VICTORY_PLACED_ORDER=1;VICTORY_FETCH_CHECK=1` | `4.2 fps / 239.3 ms` (`4.2 / 240.2` à 4k draws, n=37) | `78.1 ms` | **Rejeté** : `49.4` fetch checks/frame, `0.00` divergence ; coût sans gain |
| C | `VICTORY_TEXTURE_ROOM_PERCENT=80` | `6.1 fps / 163.3 ms` (`6.1 / 164.5` à 4k draws, n=68) | `36–41 ms / 5.8 MB` | **Prometteur, non intégré** : carte `6340 MB` au lieu de `7026–7079 MB`, mais `5668` passes sans copie hôte faute de place (risque de textures manquantes) |
| D | DLSS `balanced` | `4.0 fps / 251.1 ms` (fin de run `4.6 / 217.6`) | `95.4 ms` | **Rejeté** : GPU `103.8 ms` contre `85–90 ms` en `quality` ; pas de gain, cohérent avec un coût GPU dominé par les copies/lists hôte et non par le pixel shading |

- Décision : aucun de ces réglages n'est intégré. A, B et D sont des régressions ou des non-gains mesurés ; C n'est pas encore assez sûr (textures refusées) et doit être confirmé par deux passes appariées dans la même session (référence puis `80`) avec contrôle visuel.
- Avertissement VRAM : la carte reste au-dessus de la ligne de room (`6341 MB` en usage pour un budget de `5187 MB`) ; toute baisse de `VICTORY_TEXTURE_ROOM_PERCENT` augmente les refus de copies hôte.

#### Série 10h39–10h49 : presets et mip cap (2026-12-02)

Médianes des frames chargées (`draws >= 1000`) ; scènes comparables mais pas identiques :

| Run | Réglage | fps / ms | GPU | Copy-back | DLSS | Carte |
|---|---|---|---|---|---|---|
| `10-39-42` | référence `quality`, 1280×720, mip 1024 | `4,0 / 252,1 ms` (n=25) | `129,4 ms` | `81,5 ms / 30,6 MB` | 0 succès, 560 échecs | `7119 MB` |
| `10-45-19` | `-Preset perf-540p` sans `-Dlss` → `performance`, **960×540** mesuré | `4,2 / 242,0 ms` (n=15) | `94,2 ms` (−27 %) | `95,0 ms / 28,7 MB` | 0 succès, 362 échecs | `7202 MB` |
| `10-49-29` | `quality` + `VICTORY_LEVELS_MAX_DIM=512` | `3,8 / 263,2 ms` (n=13) | `118,9 ms` | `107,1 ms / 30,9 MB` | 0 succès, 305 échecs | `7063 MB` |

- Le correctif du lanceur est vérifié : `mode="performance"` et `first upscale dispatch render=[960, 540]`. La scène à 0,5 réduit bien le GPU de `129 → 94 ms`, mais le fps total reste ~4 : préparation `115–134 ms` et copy-back `81–107 ms` absorbent le gain. Le preset reste optionnel, pas un défaut.
- Mip `512` : seulement `7119 → 7063 MB` (−56 Mo) et `3,8 fps` ; textures > 512 px floutées. **Rejeté**, non intégré.
- Goulot désormais mesuré : le thread de soumission passe `84–152 ms/frame` à « waiting for flights », la carte est occupée à `92–98 %`.
- Cause précise de ce wait (`host.rs`, `card_steps.rs`) : la raison dominante est un fill de mémoire d'upload (`+0x20` à `+0x1e0`) bloqué par une copie « at its place in a list » (`BEHIND_PLACED`) ; `VICTORY_CARD_STEPS=2` fait déjà des milliers de fills sur la carte mais `0,2–1,0` soumissions/frame sont refusées, et chacune attend le relais entier. Le découpage `VICTORY_PLACED_ORDER=1` (déjà codé, coupure à une frontière de liste) permettrait de faire ce fill sur la carte. L'ancien A/B rejeté avait couplé `PLACED_ORDER=1` à `FETCH_CHECK=1` : le coût mesuré venait des `49,4` fetch checks, pas du découpage. À mesurer seul.
- L'utilisateur confirme que la scène 3D bouge (avec latence/ralenti) : pas de plan figé malgré les upscalings échoués.

#### Série 12h23 : `VICTORY_PLACED_ORDER=1` + instrumentation `cut_for` (2026-12-03)

- Log `victory-minivi-2026-12-03-12-23-06-13084.log` : ~10 min à `30 fps / 9 draws`, puis jeu réel `11:34:12–11:34:55` (43 s, `586–3772` draws/frame), puis **device removed** `0x887A0005` à `11:35:00`.
- `switch off = 0.00` partout : `VICTORY_PLACED_ORDER=1` atteint bien `switch::on()` (ce qui n’était pas prouvable sur `11-14-05`).
- Compteurs `cut_for` (jeu réel, 44 lignes, 633 essais cumulés) : `one list` 44,8 %, **`not BEHIND_PLACED` 24,3 %**, `no placed copy` 14,1 %, `nothing blocked` 7,9 %, `placed copy last` 7,0 %, **`SAME LIST` 1,7 %** (~1/frame en fin de run), `cut` 0,05 % (3 coupes), `split failed` 0.
- Verdict : `SAME LIST` est réel mais **marginal** ; il ne justifie pas une découpe intra-liste. Le blocage dominant est **`not BEHIND_PLACED`** (24,3 % des essais) : `plan(..., by_order=true)` ne trouve pas de paire copie placée/lecteur conflictuel. `one list` était gonflé par un comptage trop tôt ; les compteurs et la trace `not BEHIND_PLACED` sont affinés dans le code (diagnostics).
- Perf jeu réel : **`4,4–6,9 fps / 146–227 ms`**, médiane ≈ `6,6 / 150,9`, préparation `77–194 ms`, copy-back `66–117 ms`, GPU `0–65 ms`, DLSS `0` upscale / `1,00` échec par frame (`out of VRAM (39)`), carte **`6,67 GB / 5,19 GB`** de budget, `3488` buffers carte refusés.
- Échec nouveau : **device removed** après 10 soumissions en avance et 152 listes. Reproduire sans `PLACED_ORDER` et relancer avec `VICTORY_D3D12_DEBUG=1` (build diag déjà requis) pour nommer la commande fautive ; ne pas empiler d’essais tant que ce n’est pas tranché.

#### Série 23h20–11h18 : VRAM, `PLACED_ORDER` et pool de textures (2026-12-03/04)

- Run de référence `23-20-14` (sans `PLACED_ORDER`) : **39 min, fin propre, aucun `device removed`**. Jeu réel (383 relevés, draws médians `3851`) : **4,0 fps / 252,8 ms** médians, plage `2,7–6,3 fps`. Le `device removed` du run `12-23-06` n'est donc pas reproductible.
- Run `00-25-22` (`PLACED_ORDER=1`, `D3D12_DEBUG=1`) : **31 min, fin propre, aucun `device removed`** ; jeu réel (165 relevés, draws médians `4559`) : **3,9 fps / 255,8 ms**. `cut_for` montre `cut = 0,25`/frame (1,7 %) avec `no placed copy = 8,00` et `not BEHIND_PLACED = 3,50`, dont les sous-raisons `ok: taken steps after the placed copy do not meet it` et `ok: the placed copy is the last taken step`. **Aucune coupe manquante à corriger : `PLACED_ORDER` reste désactivé par défaut.** Le calque debug D3D12 n'a pas pu s'attacher (`0x887A002D`, composant SDK absent) ; DRED/breadcrumbs étaient actifs.
- `00-25-22` : `waited for flights` = **53,8 ms** en `0,25` attente/frame pour un fill `+0xf0` dans une écriture déclarée **précise** (`0xbd0`), refusée pour `BEHIND_PLACED`. Le cas n'est donc pas la vue large `0x30e90000+0xae00000` du run de référence.

| Essai VRAM | Réglage | Jeu réel (fps / ms médians) | DLSS | Carte (usage / budget) | Blocs de pool | Verdict |
|---|---|---|---|---|---|---|
| 1.a | `VICTORY_CARD_BUFFERS_MB=512; VICTORY_CARD_WINDOWS_MB=0` | aucun gameplay (30 fps / 1 draw) | 0 succès, 0 échec | — | — | Non concluant |
| 1.b | `VICTORY_TEXTURE_KEEP=0; VICTORY_TEXTURE_SWEEP='whole'` | `3,9 / 265,4` (n=20, 3319 draws) | `0` succès, `1,00` échec, 422 avertissements | `7049 / 5187 MB` | `4992 MB` textures + `384 MB` staging | **Rejeté** |
| 1.c | `VICTORY_TEXTURE_POOL=0` | **`9,6 / 111,4`** (n=27, 3856 draws) ; dernier relevé `10,5 / 95,3` | **`1,00` upscaling, `0,00` échec** (1322 cumulés) | `4868 / 5187 MB` | `0 MB / 0 MB` | **Intégré** |

- Mécanisme : ce sont les **blocs de textures du pool** (~5 GB) qui font dépasser le budget de 5187 MB et font échouer `slEvaluateFeature` (`out of VRAM (39)`) à chaque frame. Avec le pool désactivé, l'usage carte repasse sous le budget et le Super Resolution devient effectif.
- Effet mesuré sur les attentes : `waited for flights` passe de **32,7 ms** (1.b) à **5,1 ms** (1.c), et l'attente sur la carte de **101,7 ms** à **40,5 ms**. La piste `VICTORY_FILL_TITLE` (heuristique, risque de lire une constante avant une écriture de flight) n'est donc pas nécessaire.
- Réserve : le gameplay du run 1.c commence au moment où DLSS devient actif ; la part respective du pool et du Super Resolution dans le gain brut n'est pas isolée. La chaîne causale, elle, l'est : pool off → VRAM sous budget → upscaling réussi → moins d'attentes.
- Décision initiale : `VICTORY_TEXTURE_POOL=0` est devenu le défaut de `scripts/play-minivi.ps1`. Aucun `device removed`, aucune erreur et fin propre (`title suspended`) sur les trois runs.

##### Suite : run `11-47-52` (session longue, 2026-12-04)

- `148` relevés de jeu réel : **`8,3 fps / 121,8 ms`** médians (draws médians `4734`). Fin propre, aucune erreur, aucun `device removed`. Le gain initial est donc réel mais plus faible que sur la courte session 1.c (`9,6 / 111,4`).
- Le DLSS **retombe en échec** : `5569` upscalings cumulés, puis `1170` avertissements `out of VRAM` et `1.00 failed`/frame à la fin. Chronologie de l'usage carte (budget `5187 MB`) : `4812 MB` à 10:50 → `5119 MB` à 10:57, DLSS encore `1.00` upscaling ; `5185 MB` à 10:58 (`0,54` upscaling, `0,38` échec) ; `5212–5247 MB` à partir de 11:01, DLSS `0,00` upscaling / `1,00` échec. Il manque donc environ **100 MB** de marge pour que le Super Resolution reste actif.
- Textures noires expliquées : la file a **`5895` slots en attente**, le plus ancien écrit il y a `239` frames, et les textures servies pour la première fois arrivent **`124,2` frames après** leur dû (jusqu'à `230`). Dans le run avec pool, la file était de `276–357` slots et le service à **`0,5` frame** près. Sans pool, chaque texture coûte sa propre allocation (~310 µs) et le rattrapage est désactivé (`VICTORY_TEXTURE_CATCHUP=0` dans le lanceur), alors que le code documente `2–3 minutes de surfaces noires` pour ce cas.
- Verdict révisé : `VICTORY_TEXTURE_POOL=0` **seul n'est pas une configuration finale** : il supprime la réserve de 5 GB au prix d'une dérive VRAM qui recasse DLSS après ~8 min, et d'un backlog de textures qui rend des surfaces noires. La décision du commit `6c8ccb5` reste provisoire tant que ces deux points ne sont pas traités.
- Pistes à mesurer isolément : (a) activer le rattrapage (`VICTORY_TEXTURE_CATCHUP=1`, déjà codé, triplent le budget de la passe tant que le backlog dépasse `1024` slots) pour les textures noires ; (b) retrouver ~100–150 MB de marge VRAM avant de conclure sur la stabilité de DLSS. Ne pas empiler les deux sans logs séparés.

##### Suite : run `12-15-44`, rattrapage activé (2026-12-04)

- `VICTORY_TEXTURE_CATCHUP=1` avec `VICTORY_TEXTURE_POOL=0` : `32` relevés de jeu réel, **`8,5 fps / 119,5 ms`** médians (p25 `8,2`, p75 `9,0`, `5999` draws médians ; dernier `7,9 / 126,4`).
- VRAM : maximum **`4890 MB`**, dernier `4831 MB` pour un budget de `5187 MB`. DLSS **`1.00` upscaling, `0.00` échec** sur tout le run, `0` avertissement `out of VRAM`, `0` erreur, `0` `device removed`, fin propre (`title suspended`).
- File de textures : `0` slot dû pendant l'essentiel du run ; en fin de run `61–231` dus, service à **`0,7–0,8` frame** après leur dû (contre `124,2` frames sur `11-47-52`). `waited for flights` : **`11,4 ms`**.
- Réserve : le run ne dure qu'environ **6 min**, alors que la chute DLSS de `11-47-52` était apparue vers **8–10 min**. La stabilité longue n'est donc pas encore prouvée ; la configuration reste provisoire jusqu'à un run de 15–20 min.
- Décision : `VICTORY_TEXTURE_CATCHUP=1` devient le défaut de `scripts/play-minivi.ps1` et de la sous-commande `play` (`apps/victory/src/play.rs`), avec `VICTORY_TEXTURE_POOL=0`.

##### Correctifs de diagnostics (2026-12-04)

- `POOL: the card reads a pooled texture's first level past the end of the piece it was placed in` : les faux positifs venaient d'un cache de blocs keyé par l'adresse du heap. Un heap libéré laisse son adresse au suivant, qui héritait du `block` de l'ancien. Le cache est désormais keyé par l'id du book (`book::id_of`), jamais réutilisé et purgé à la libération ; `book::block` est appelé avant `where_the_card_reads`.
- `… MB declared written in write-combined memory left on the card` : le compteur `WC_LEFT` mesure un **volume de déclarations**, pas de la mémoire occupée. Une même plage déclarée par plusieurs listes, ou par plusieurs draws d'une liste, compte à chaque fois ; il peut donc afficher ~`143 GB/frame` alors que la carte ne détient que les quelques buffers concernés. La ligne et le commentaire du compteur le disent maintenant explicitement.

#### Série 11h14 : `VICTORY_PLACED_ORDER=1` seul (2026-12-02)

- Le log `victory-minivi-2026-12-02-11-14-05-13084.log` contient `8 min` de chargement (`draws=11`, `30.3 fps` sans scène, `card_steps=0`) puis `~2,5 min` de jeu réel (`10:22–10:25`, `~4 560` draws/frame). Seule cette dernière fenêtre compte.
- Médiane de jeu : **`3,85 fps / 257 ms`** contre **`4,0 / 252,1 ms`** pour la référence `10-39-42` ; `waited for flights` médian `40 ms` contre `38,3 ms` ; attends `BEHIND_PLACED` `+0x1e0`/`+0x20` toujours `63–108 ms` ; refus `0,4–0,8` par impression ; DLSS toujours `0` upscale, `1,00` échec/frame ; carte `6968 MB` pour `5187 MB`.
- Verdict : **aucun gain mesuré, non intégré**. Le log n'écho pas la valeur du switch, donc on ne peut pas prouver qu'elle a été transmise ; mais même activée, le mécanisme n'a pas changé.
- Explication code (`host/card_steps.rs`) : `cut_for` ne coupe qu'à une **frontière de liste** ; si la copie placée et le fill en conflit sont dans la **même liste**, aucun découpage n'est possible. De plus, `plan(..., by_order=true)` refuse encore `BEHIND_PLACED` dès qu'une étape postérieure entre en conflit.
- Instrumentation ajoutée (`CutWhy`, `CUT`, `cut_note`) : une ligne `cut behind a placed copy, per frame (VICTORY_PLACED_ORDER): … SAME LIST …` distingue désormais chaque cause d'échec (`switch off`, `one list`, `no placed copy`, `same list`, `split failed`, `cut`). Le prochain run avec `PLACED_ORDER=1` doit la montrer ; si `SAME LIST` est non nul, il faudra un découpage à l'intérieur d'une liste, avec test unitaire dédié, avant toute activation par défaut.

#### DLSS Super Resolution n'upscale pas : `out of VRAM` (2026-12-02)

- Dans les huit runs, `DLSS per frame` finit à `0.00 upscalings by DLSS, 1.00 failed, 0.00 left to the title's FidelityFX` : l'échec arrive dès le **premier** upscaling (`id=1`) dans les trois derniers runs, avec `slEvaluateFeature: out of VRAM (39)` (`560`, `362` et `305` échecs). `2 054` occurrences de l'erreur VRAM dans le run de référence de 07h53, `10 404` dans l'essai B. Au premier essai du run `10-39-42`, la carte était déjà à `5646 MB` pour un budget de `5187 MB`.
- Cause mesurée : la carte est déjà au-dessus de son budget — `5505 MB` en usage pour `5187 MB`, plus `4292 MB` de mémoire partagée avec le PC ; `3834` textures du titre sans copie hôte (`4125 MB`), `5709` copies hôte vivantes (`2945 MB`), `1877` passes refusées faute de place.
- Conséquence : une frame dont l'upscaling échoue garde le contenu précédent de l'output — DLSS a pris le dispatch, donc la passe FidelityFX du titre ne tourne pas non plus. Les comparaisons de temps GPU `quality`/`balanced` (essai D) ne mesurent donc pas DLSS : la scène est rendue à l'échelle demandée, sans passe d'upscale exécutée. Un run ne prouve DLSS que si `upscalings by DLSS` est non nul.
- Levier suivant : réduire les textures réellement résidentes, pas la ligne de room. `VICTORY_LEVELS_MAX_DIM` est le seul réglage de preset qui change quelque chose aujourd'hui (`max_dim=1024` dans les logs) : `512` libère de la VRAM mais floute les textures > 512 px, à valider visuellement.
- Lecture du code (`resource.rs`, `pool.rs`, `shadow.rs`) : les `4864 MB` de blocs de textures sont des heaps `DEFAULT` de 64 MiB déjà engagés ; les `2090 MB` « libres » ne sont que des places inside ces blocs, réservées aux textures non-RT/DS, inutilisables par NGX. Les `1348 MB` de copies de rendu/profondeur ne sont jamais évacuées (leur contenu n'existe que côté hôte) ; le sweep ne libère que les copies relisibles depuis la mémoire du titre, et seulement si aucune liste/slot ne les référence (`981 MB` libérés depuis le début, souvent réfaits ensuite). Aucun mécanisme de réserve VRAM pour NGX n'existe.
- Pistes sans perte de texture, mesurées le 2026-12-04 (voir série 23h20–11h18) : `VICTORY_CARD_BUFFERS_MB=512` + `VICTORY_CARD_WINDOWS_MB=0` non concluant ; `VICTORY_TEXTURE_KEEP=0` + `VICTORY_TEXTURE_SWEEP=whole` rejeté (DLSS toujours en échec) ; **`VICTORY_TEXTURE_POOL=0` intégré** : supprime la réserve de blocs (~5 GB) au prix d'allocations séparées, mais c'est le seul réglage qui remet la carte sous le budget et rend DLSS effectif.

- Piste suivante : le plancher est le GPU (`83–96 ms` dans le meilleur run), pas le copy-back. Bug corrigé : `perf-540p` et `balanced-720p` étaient identiques — `VICTORY_RENDER_SCALE` n'était lu par personne, il est retiré du lanceur. `perf-540p` vaut maintenant DLSS `performance` (`0.5`, mip max `1024`). Test : `-Preset perf-540p -NoSmoothMotion` sans `-Dlss` (pour que le preset choisisse le mode), en exigeant `upscalings by DLSS` > 0 et un contrôle visuel.
- Composition `overlay` seule (diagnostic, pas une configuration valide) : `2.2 fps, 447.7 ms/frame`, `110.2 ms` GPU, `158.9 ms` copy-back / `38.0 MB`.
- Avertissement connu encore présent : `host view heap capped at 1000000; views past it read a null slot count=1245184`. Aucun épuisement dynamique de slot trouvé.
- Avertissement connu : `pool: a texture's first level lies past its piece's start` (`94–95` fois par run, mêmes textures). L'image reste correcte, mais le placement du mip 0 est à vérifier (lecture hors pièce possible).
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
