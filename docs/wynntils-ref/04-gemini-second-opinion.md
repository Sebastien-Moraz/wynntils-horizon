# 04 — Second avis architecture & analyse d'écarts (Wynntils Java ↔ Wynntils Horizon)

> **Périmètre** : analyse comparative indépendante entre **Wynntils Artemis (Java)** (`/home/dev/wynntils-java-ref`) et **Wynntils Horizon (Rust)** (`/home/dev/wynntils-horizon/src/`), tenant compte des contraintes dures d'Horizon : **100 % `mod_api`**, **zéro mixin**, `#![deny(unsafe_code)]`, **0 crate externe** à ce stade, et **`src/core/` pur Rust**.

---

## 1. Invariants de conception de Wynntils Java (Artemis)

La robustesse de Wynntils face à Wynncraft 2.1+ repose moins sur ses features individuelles que sur **sept invariants structurels** qui évitent de perdre de l'information ou de répéter des calculs coûteux.

### 1.1 `StyledText` : ne jamais détruire le style avant de parser
Dans [`StyledText.java`](file:///home/dev/wynntils-java-ref/common/src/main/java/com/wynntils/core/text/StyledText.java#L41-L157) et [`PartStyle.java`](file:///home/dev/wynntils-java-ref/common/src/main/java/com/wynntils/core/text/PartStyle.java#L22-L140), tout composant Minecraft (`Component`) est converti une fois en liste plate de `StyledTextPart` en héritant explicitement de :
- `color` / `shadowColor` (héritage DFS depuis le parent, y compris hex `§#rrggbb`),
- décorations (`bold`, `italic`, `underlined`, `strikethrough`, `obfuscated`),
- `clickEvent` / `hoverEvent` (dédupliqués et indexés par `StyledText`),
- **`font`** (`FontDescription` : resource packs, sprites d'atlas, glyphes joueur), mappé vers des codes courts par [`FontLookup.java`](file:///home/dev/wynntils-java-ref/common/src/main/java/com/wynntils/core/text/FontLookup.java#L12-L36) et listé dans [`CommonFonts.java`](file:///home/dev/wynntils-java-ref/common/src/main/java/com/wynntils/core/text/fonts/CommonFonts.java#L11-L43) (`hud/gameplay/default/top_right`, `tooltip/divider`, `tooltip/identification/major`, `tooltip/socket`, `chat/tile`, etc.).

Le texte nu (`getStringWithoutFormatting()`) n'est demandé qu'**en dernier ressort**, une fois le routage par font/couleur effectué. C'est ce qui rend fiables les parseurs Wynncraft 2.1+ ([`WynnItemParser.java`](file:///home/dev/wynntils-java-ref/common/src/main/java/com/wynntils/models/wynnitem/parsing/WynnItemParser.java#L58-L100), [`RecipientType.java`](file:///home/dev/wynntils-java-ref/common/src/main/java/com/wynntils/handlers/chat/type/RecipientType.java#L10-L35), [`ActionBarHandler.java`](file:///home/dev/wynntils-java-ref/common/src/main/java/com/wynntils/handlers/actionbar/ActionBarHandler.java#L25-L85)).

### 1.2 `ItemHandler` : parser une seule fois, annoter l'instance
[`ItemHandler.java`](file:///home/dev/wynntils-java-ref/common/src/main/java/com/wynntils/handlers/item/ItemHandler.java#L55-L380) attache une `ItemAnnotation` (typiquement un `WynnItem`) à chaque `ItemStack` via le mixin `ItemStackExtension`.
- Le parsing n'est déclenché qu'aux **événements de mutation** : `SetSlotEvent`, `SetCarriedItemEvent`, `ContainerSetSlotEvent`, `ContainerSetContentEvent`, `ItemStackSplitEvent`, `SetEntityDataEvent`.
- Avant de re-parser, il compare `similarStack`, les composants de lore (`hasSameLoreComponents`) et le nom normalisé.
- Il gère explicitement les cas tordus de Wynncraft : **items wildcard** (skins sur `DIAMOND_SHOVEL`/`DIAMOND_PICKAXE`), **items paginés** (`PagedItemUpdateTracker`) et transfert temporaire au clic poudre (`PendingPowderTarget`).
- Les features de rendu (tooltips, surlignage conteneur, recherche) lisent uniquement l'annotation en cache, en O(1).

### 1.3 `ActionBarHandler` : découpage par font et par segments
[`ActionBarHandler.java`](file:///home/dev/wynntils-java-ref/common/src/main/java/com/wynntils/handlers/actionbar/ActionBarHandler.java#L24-L179) suit un pipeline strict :
1. Conversion en `StyledText`, puis court-circuit si identique à `lastParsedActionBarText`.
2. **Séparation par font** : tout `StyledTextPart` portant la font `hud/gameplay/default/top_right` est isolé comme bloc de coordonnées avant le parsing des autres segments.
3. Exécution de `ActionBarSegmentMatcher` indépendants, tri par `startIndex`, puis création de `FallbackSegment` pour les zones non reconnues (indispensable en dev pour repérer les nouveaux éléments serveur).
4. Émission de `ActionBarUpdatedEvent` (modèles) puis `ActionBarRenderEvent` (masquage sélectif par **suppression d'intervalles d'indices en ordre inverse**, sans casser les autres parties stylées).

### 1.4 `ChatHandler` & `RecipientType` : classification par signature de rendu
[`ChatHandler.java`](file:///home/dev/wynntils-java-ref/common/src/main/java/com/wynntils/handlers/chat/ChatHandler.java#L41-L137) est une passerelle fine :
- Il convertit chaque message en `StyledText`, détermine le `RecipientType` ([`RecipientType.java`](file:///home/dev/wynntils-java-ref/common/src/main/java/com/wynntils/handlers/chat/type/RecipientType.java#L10-L35)), puis publie successivement `ChatMessageEvent.Match` (lecture/annulation) et `ChatMessageEvent.Edit` (réécriture).
- Les canaux (`GLOBAL`, `LOCAL`, `GUILD`, `PARTY`, `PRIVATE`, `SHOUT`, `PETS`, `GAME_MESSAGE`) sont identifiés par combinaison **couleur hex/legacy + glyphes PUA de tête ou de continuation** (ex. `(\uDAFF\uDFFC\uE006\uDAFF\uDFFF\uE002\uDAFF\uDFFE)|(\uDAFF\uDFFC\uE001\uDB00\uDC06)` pour `GUILD`), et non par devinette de mots-clés.
- **Précision importante** : dans la version inspectée, `ChatHandler` lui-même ne réassemble **pas** les messages multi-lignes en un seul événement ; les préfixes de continuation (`\uDAFF\uDFFC\uE001\uDB00\uDC06`, `\uE001`) sont absorbés par les regex de `RecipientType` et des features comme `MessageFilterFeature`.
- Il gère aussi une file d'envoi sortant cadencée à 1 message / 20 ticks (`chatQueue`).

### 1.5 `ContainerModel` : typage explicite des écrans
[`ContainerModel.java`](file:///home/dev/wynntils-java-ref/common/src/main/java/com/wynntils/models/containers/ContainerModel.java#L84-L180) et [`Container.java`](file:///home/dev/wynntils-java-ref/common/src/main/java/com/wynntils/models/containers/Container.java#L12-L52) enregistrent ~50+ types de conteneurs (`AccountBankContainer`, `CharacterBankContainer`, `GuildBankContainer`, `BookshelfContainer`, `TradeMarket*`, `ContentBookContainer`, `LootChestContainer`, `LootrunRewardChestContainer`, `RaidRewardChestContainer`, `ItemIdentifierContainer`, etc.).
- Détection prioritaire par `matchesTitle(Component)` sur `MenuOpenedEvent.Pre`, puis fallback `isScreen(Screen)` sur `ScreenInitEvent.Pre`, et reset sur `ScreenClosedEvent.Post`.
- Les features (recherche, surlignage, pagination, stats) se branchent sur le **type de conteneur**, jamais sur un simple test « est-ce un écran d'inventaire ? ».

### 1.6 `ItemFilterService` : langage de requête typé sur le modèle
[`ItemFilterService.java`](file:///home/dev/wynntils-java-ref/common/src/main/java/com/wynntils/services/itemfilter/ItemFilterService.java#L99-L160) sépare totalement le parsing de requête de l'évaluation :
- Tokens `clé:valeur` résolus contre ~50 `ItemStatProvider` (gear, crafted, mounts, territories, trade market : `rarity`, `type`, `lvl`, `overall`, `durability`, `price`, stats d'identification, etc.) et des fabriques de filtres (`Boolean`, `String`, `Ranged`, `Percentage`).
- Support natif du tri (`sort:clé` et `sort:^clé` inversé), de presets persistés, et retour structuré des **plages de coloration syntaxique** (`colorRanges`) + messages d'erreur (`errors`).
- Évaluation directe sur les `WynnItem` annotés — aucun re-parsing de lore.

### 1.7 `Overlay`, `InfoBoxOverlay`, `BarOverlay` & tooltips
- [`Overlay.java`](file:///home/dev/wynntils-java-ref/common/src/main/java/com/wynntils/core/consumers/overlays/Overlay.java#L31-L119) définit un contrat commun : `position` (ancre section/coin/bord + alignements), `size`, `userEnabled`, `placementLocked`, `renderOrder`, `enabledTemplate`.
- [`InfoBoxOverlay.java`](file:///home/dev/wynntils-java-ref/common/src/main/java/com/wynntils/overlays/infobox/InfoBoxOverlay.java#L27-L116) et [`BarOverlay.java`](file:///home/dev/wynntils-java-ref/common/src/main/java/com/wynntils/core/consumers/overlays/BarOverlay.java#L28-L110) évaluent leurs templates (`{x(my_loc):0}`, couleur, progression) **dans `tick()`** avec mise en cache et affichage d'erreur in-place, jamais par re-parsing au rendu.
- Les tooltips passent par [`TooltipBuilder.java`](file:///home/dev/wynntils-java-ref/common/src/main/java/com/wynntils/handlers/tooltip/TooltipBuilder.java#L44-L80) (cache invalidé sur changement de `ClassType` ou `TooltipOptions`, séparateurs/icônes de font custom) et [`StatCalculator.java`](file:///home/dev/wynntils-java-ref/common/src/main/java/com/wynntils/models/stats/StatCalculator.java#L176-L289) sait utiliser la **jauge de roll vanilla** (`vanillaMeter`) en secours quand un item est hors bornes API.

### 1.8 Sources externes : Athena / Static Data / Hades vs Wynncraft API v3
D'après [`UrlId.java`](file:///home/dev/wynntils-java-ref/common/src/main/java/com/wynntils/core/net/UrlId.java#L19-L80) et `urls.json` :

| Source | Domaine | Rôle dans Wynntils Java |
| :--- | :--- | :--- |
| **Wynntils Static Data** | `cdn.wynntils.com/static/` | Référentiels versionnés par MD5 : `gear.json`, `ingredients.json`, `sets.json`, `tomes.json`, `charms.json`, `materials.json`, `identification_keys.json`, `maps.json` (+ PNG de carte), `places/services/caves`, `quests.json`, `lootrun_tasks_named_v2.json`. |
| **Athena** | `athena.wynntils.com` | Backend Wynntils : caches agrégés (`guildList`, `serverList`, `territoryList`, `leaderboard`, `lootPools`, `worldEvents`), **`itemWeights`**, auth/compte Wynntils, updates, crash reports. |
| **Hades** | Protocole dédié ([`HadesService.java`](file:///home/dev/wynntils-java-ref/common/src/main/java/com/wynntils/services/hades/HadesService.java#L79-L119)) | Temps réel entre utilisateurs Wynntils (positions de party/guilde, partage de gear, pings 3D). Optionnel pour un mod solo/QoL. |
| **Wynncraft API v3** | `api.wynncraft.com/v3/` | Données live publiques : `player/{id}?fullResult`, `guild/{name}`, `guild/list/territory`, `leaderboards/{type}`. |

Wynntils ne télécharge **pas** la DB complète brute de Wynncraft API v3 côté client : il s'appuie sur `cdn.wynntils.com/static/` (plus léger, scindé, checksum MD5).

---

## 2. Écarts concrets dans `/home/dev/wynntils-horizon`

| Domaine | État actuel (`src/core/`, `src/features/`) | Écart / bug critique | Gravité |
| :--- | :--- | :--- | :--- |
| **Perte de style (`.plain()`)** | [`lib.rs`](file:///home/dev/wynntils-horizon/src/lib.rs#L126), [`sync.rs`](file:///home/dev/wynntils-horizon/src/features/sync.rs#L27-L44), [`tooltips.rs`](file:///home/dev/wynntils-horizon/src/features/tooltips.rs#L15-L23), [`containers.rs`](file:///home/dev/wynntils-horizon/src/features/containers.rs#L204-L206), [`dump.rs`](file:///home/dev/wynntils-horizon/src/features/dump.rs#L26-L91) appellent tous `Text::plain()`. | **`mod_api::Text` conserve pourtant `style.color`, `style.font`, `click`, `hover`, `children`** (`horizon-mod-vocab/src/text/mod.rs`). `.plain()` détruit tout : les tests sur `§#20aa20ff` / `§#3cb0e6ff` / `§5` dans [`items.rs`](file:///home/dev/wynntils-horizon/src/core/items.rs#L16-L17) et `before.contains("§b")` dans [`chat.rs`](file:///home/dev/wynntils-horizon/src/core/chat.rs#L145) deviennent **du code mort en jeu** (confirmé par le dump live `held_item.lore[18]` sans aucun `§`). | **Critique** |
| **Parsing d'items par frame** | [`containers.rs::draw_slot`](file:///home/dev/wynntils-horizon/src/features/containers.rs#L186-L220) copie `name` + `lore: Vec<String>`, appelle `items::parse(...)`, puis `query.matches(...)` (qui refait `clean().to_lowercase()` sur chaque ligne !) pour **chaque slot à chaque frame**. [`tooltips.rs::enrich`](file:///home/dev/wynntils-horizon/src/features/tooltips.rs#L14-L25) fait pareil. | Aucun cache d'items. Coût CPU/allocations O(slots × lore × FPS) qui va empirer dès que la banque ou le Trade Market auront 54 slots + règles de filtre. | **Critique** |
| **Détection de conteneurs** | [`containers.rs::is_container`](file:///home/dev/wynntils-horizon/src/features/containers.rs#L173-L177) : `screen == "inventory"`. | `ScreenView` expose déjà `menu: Option<&str>`, `title: Option<&Text>` et `slots: usize`. Sans les lire, la barre de recherche apparaît sur l'inventaire personnel (`menu == None`), le lobby, la sélection de personnage, l'arbre de compétences, etc., et interdit toute logique dédiée (banque, Trade Market, Loot Chest). | **Haute** |
| **Chat & Actionbar** | [`actionbar.rs`](file:///home/dev/wynntils-horizon/src/core/actionbar.rs#L71-L82) décode très bien les glyphes/spacers du dump live (bon point). [`chat.rs`](file:///home/dev/wynntils-horizon/src/core/chat.rs#L80-L185) classe par tags ASCII + mots-clés + dédup/timestamps. | Actionbar : pas d'architecture à segments extensibles, ni séparation par `font` (`top_right`), ni masquage sélectif. Chat : pas de `RecipientType` PUA/couleur/font (`GLOBAL`/`LOCAL`/`SHOUT`/`PETS`), préfixes de continuation multi-lignes (`\uDAFF\uDFFC\uE001\uDB00\uDC06`) ignorés, et branche `§b` inactive. | **Haute** |
| **Recherche conteneur** | [`search.rs`](file:///home/dev/wynntils-horizon/src/core/search.rs#L10-L82) : `@rarity` / `rarity:` + sous-chaînes AND sur texte nettoyé. | Pas de filtres typés (`stat>=x`, `lvl:80-100`, `type:`, `overall>=80`, `shiny:true`), pas de tri (`sort:`), pas de feedback d'erreur ni coloration syntaxique, pas de presets. | **Moyenne** |
| **Tooltips, jauge vanilla & poids** | [`tooltips.rs`](file:///home/dev/wynntils-horizon/src/features/tooltips.rs#L28-L86) ajoute `[min..max] (pct%)` en enfant `minecraft:default` (propre). [`rolls.rs`](file:///home/dev/wynntils-horizon/src/core/rolls.rs#L294-L331) gère bien les stats inversées (`min > max`). | Ignore totalement la **jauge de roll vanilla** déjà présente dans le dump live (`\u{E023}\u{CFFF7}\u{E005}` sur `held_item.lore[18]`). Pas de `ItemWeight`, pas de stats crafted/durabilité/consommables/dégâts élémentaires complets, ni de groupement/masquage des lignes vanilla. | **Moyenne** |
| **Système d'overlays HUD** | [`hud.rs`](file:///home/dev/wynntils-horizon/src/features/hud.rs#L11-L97) : **une seule boîte** figée en `(4.0, 18.0)` avec 2 barres + 3 lignes. | Même `config.hud_x` / `config.hud_y` ([`config.rs`](file:///home/dev/wynntils-horizon/src/core/config.rs#L16-L17)) ne sont pas utilisés ! Pas de widgets indépendants, d'ancres écran, d'ordre de rendu ni d'édition de layout. | **Moyenne** |
| **Carte / minimap & pipeline API** | [`world_render.rs`](file:///home/dev/wynntils-horizon/src/features/world_render.rs#L26-L120) + [`waypoints.rs`](file:///home/dev/wynntils-horizon/src/core/waypoints.rs#L167-L170) : beams 3D, chemin lootrun, marqueurs minimap (`MinimapMarker`) et quelques villes codées en dur. | **Aucun pipeline de tuiles raster** (`create_dynamic_texture`). [`api_sync.rs`](file:///home/dev/wynntils-horizon/src/features/api_sync.rs#L12-L16) tape `api.wynncraft.com/v3/item/database?fullResult` via `http_get_with_limit` (**plafond 8 MiB**, pas de redirects ni headers custom) — fragile quand la réponse grossit. | **Moyenne** |

---

## 3. Architecture cible recommandée sur Horizon `mod_api`

### 3.1 Ce qu'il faut adopter directement de Wynntils Java (version idiomatique Rust)
1. **`StyledText` interne pur Rust (`src/core/styled_text.rs`)** + adaptateur unique `from_mod_api(&mod_api::Text)` dans `src/features/text_adapter.rs`.
   - Structure plate : `Vec<StyledPart { text: String, color: Option<u32>, font: Option<FontId>, flags: u8, click: Option<ClickAction>, hover: Option<HoverInfo> }>` (où `FontId` est un petit `enum` couvrant `Default`, `HudTopRight`, `TooltipDivider`, `TooltipMeter`, `ChatTile`, `Other(u32)` interné).
   - Avantage : `src/core/` reste 100 % pur Rust, et les tests peuvent capturer des dumps **stylés** (font + hex color + texte) au lieu de `.plain()`.
2. **`ItemCache` sans mixin (`src/features/item_cache.rs` ou `src/models/inventory.rs`)**.
   - Remplace `ItemStackExtension` : `HashMap<ItemFingerprint, Option<Arc<WynnItem>>>` indexé par `(item_id, count, damage, name_hash, lore_hash)` (ou par `(menu_id, slot)` + empreinte rapide pour court-circuiter avant même de cloner `lore` si le host expose un hash ou au minimum limiter le re-parsing à `client_menu_contents_synced` / changement de slot).
   - Capacité bornée (ex. 512 entrées), vidé au `screen_closing` et à la déconnexion. `draw_slot`, `tooltips::enrich` et `SearchQuery::matches` consomment `&WynnItem` directement.
3. **`ContainerKind` exhaustif (`src/core/containers.rs`)**.
   - Un `enum` + fonction `classify(menu: Option<&str>, title: &StyledText, slots: usize) -> ContainerKind` (`PlayerInventory`, `AccountBank`, `CharacterBank`, `GuildBank`, `TradeMarket`, `LootChest`, `LootrunReward`, `ContentBook`, `Identifier`, `Unknown`).
   - Coupe immédiatement la barre de recherche hors conteneurs pertinents et prépare les features contextuelles (prix/valeurs, highlight de rareté par écran, verrouillage).
4. **Segments modulaires d'ActionBar & `RecipientType` PUA/font**.
   - `actionbar::parse(&StyledText)` découpe d'abord par `FontId::HudTopRight` puis exécute des parseurs indépendants (`Health`, `Mana`, `Spell`, `Coordinates`, `Unknown`), avec cache sur la dernière valeur brute dans `WynnState` (déjà amorcé !).
   - `chat::classify(&StyledText)` utilise les préfixes couleur+PUA pour les canaux officiels (et les préfixes de continuation `\uDAFF\uDFFC\uE001\uDB00\uDC06`), avec repli prudent vers les heuristiques uniquement pour `Info`/`System`.
5. **Jauge vanilla + moteur de recherche typé sur `&WynnItem`**.
   - Parser `\u{E023}` (`TooltipIdentificationMeterFont`) dans `items.rs` : chaque `IdentifiedStat` gagne `vanilla_meter: Option<u8>` (0..100%), utilisé comme fallback dans `rolls.rs` quand l'item est absent de la DB API ou hors bornes.
   - Faire évoluer `SearchQuery` en `Vec<Predicate>` typés (`Rarity`, `Kind`, `Level(Range)`, `Stat { id, op, value }`, `Overall(Range)`, `Shiny(bool)`, `Text(String)`) évalués sur `&WynnItem` sans allocation par frame.
6. **Registre d'overlays modulaires (`src/core/hud_layout.rs` + `src/features/hud/`)**.
   - Remplacer la boîte unique par un `Vec<OverlayConfig>` typé (`id: OverlayId`, `enabled`, `anchor: Corner/Edge`, `offset: [f32; 2]`, `scale`), avec `OverlayView` pré-formatée au changement d'état (comme `HudView` actuel).

### 3.2 Ce qu'il faut simplifier (ou différer)
- **Pas de `Managers.Function` complet ni de 40+ overlays** : des widgets Rust typés (`HealthBar`, `ManaBar`, `SpellCast`, `WorldQuestBadge`, `Tracker`, `Coordinates`) couvrent 90 % du besoin pour 5 % de la complexité.
- **Pas d'Athena ni de Hades au démarrage** : zéro dépendance à un backend propriétaire tiers. Pour les poids d'items (`ItemWeight`), supporter un fichier JSON local optionnel dans `data_dir()` avant d'envisager un téléchargement distant.
- **Pas de 60+ sous-classes de `Container`** : un `enum ContainerKind` + table de règles de matching suffit largement en Rust.
- **Contraintes réseau & 0 crate externe** :
  - `ClientHost::http_get_with_limit` plafonne à **8 MiB**, sans redirects ni headers custom. Pour la DB d'items sans crate externe, vérifier la taille réelle de `api.wynncraft.com/v3/item/database?fullResult` ; si elle approche/dépasse 8 MiB, basculer vers des requêtes filtrées/paginées (`type=weapon`, `armour`, etc.) fusionnées dans `items_cache.json`.
  - Pour la **carte raster (`create_dynamic_texture`)**, sans crate `png`/`flate2`, le client ne peut pas décoder des PNG téléchargés. Deux options propres : (a) un outil offline convertissant les tuiles en format brut/atlas RGBA léger, ou (b) une décision explicite ultérieure d'autoriser une unique crate minimaliste (`png` ou `miniz_oxide`) verrouillée via `horizon-launcher native-lock .`.

### 3.3 Ordre de réalisation recommandé

```mermaid
flowchart LR
    A["1. StyledText + Dump stylé"] --> B["2. ItemCache + ContainerKind"]
    B --> C["3. Chat/ActionBar font-aware + Jauge vanilla"]
    C --> D["4. SearchQuery typé sur WynnItem"]
    D --> E["5. HUD multi-widgets + Layout config"]
    E --> F["6. Pipeline API paginé + Poids locaux"]
    F --> G["7. Tuiles carte (dynamic texture)"]
```

| Étape | Objectif concret | Fichiers principalement touchés | Critère de validation |
| :---: | :--- | :--- | :--- |
| **1** | Introduire `StyledText` + adaptateur `mod_api::Text` et mettre à jour `/wynn dump` pour préserver `color`, `font`, `click`, `hover`. | `src/core/styled_text.rs`, `src/features/text_adapter.rs`, `src/features/dump.rs`, `src/features/sync.rs`, `src/lib.rs` | Nouveau dump live contenant les vraies couleurs hex et `font` ids ; zéro `.plain()` sur les chemins de parsing. |
| **2** | Ajouter `ItemCache` borné + `ContainerKind` (exploitant `ScreenView.menu`, `title`, `slots`). | `src/core/containers.rs`, `src/features/item_cache.rs`, `src/features/containers.rs`, `src/features/tooltips.rs` | Plus aucun `items::parse` par frame sur slots inchangés ; barre de recherche absente de l'inventaire personnel et des menus lobby. |
| **3** | Migrer `items.rs` (couleurs réelles + jauge vanilla `\u{E023}`), `chat.rs` (`RecipientType` PUA/font/couleur + continuations), `actionbar.rs` (segments + `HudTopRight`). | `src/core/items.rs`, `src/core/rolls.rs`, `src/core/chat.rs`, `src/core/actionbar.rs` | Tests unitaires verts sur le **dump stylé** live (y compris `vanilla_meter` et branches `INGREDIENT_COLOR`/`§b` réactivées). |
| **4** | Remplacer `SearchQuery` sous-chaîne par des prédicats typés (`rarity:`, `lvl:`, `type:`, `stat>=`, `overall>=`) évalués sur `&WynnItem`. | `src/core/search.rs`, `src/features/containers.rs` | Recherche instantanée dans une banque 54 slots + feedback visuel d'erreur de syntaxe. |
| **5** | Découper `hud.rs` en widgets positionnables utilisant enfin `config` (`hud_layout`), avec ancres écran et toggle individuel. | `src/core/config.rs`, `src/core/state.rs`, `src/features/hud.rs` | Chaque widget (HP, Mana, Sorts, Badge, Tracker, Coords) est activable et déplaçable indépendamment. |
| **6** | Fiabiliser `api_sync.rs` (requêtes paginées/catégories sous 8 MiB) et ajouter le chargement JSON local des `ItemWeight`. | `src/features/api_sync.rs`, `src/core/rolls.rs`, `src/features/tooltips.rs` | Mise à jour fiable sans risque de troncature 8 MiB + affichage des poids configurés. |
| **7** | Carte/minimap raster via `create_dynamic_texture` (après choix technique format brut vs crate PNG verrouillée). | `src/features/map_tiles.rs`, `src/features/world_render.rs` | Rendu fluide de tuiles autour du joueur dans le budget GPU d'Horizon. |

---

## 4. Points clés à trancher avant d'écrire la suite

1. **Format de capture `/wynn dump` v2** : faire passer le dump en format structuré (texte + `color` + `font` par span) dès l'étape 1 est le plus fort multiplicateur de fiabilité pour tous les parseurs Wynncraft 2.1+.
2. **Stratégie `api_sync` (limite 8 MiB)** : vérifier la taille actuelle de `api.wynncraft.com/v3/item/database?fullResult` pour décider entre pagination par catégorie et worker HTTP dédié.
3. **Politique « 0 crate externe » pour la carte** : décider si l'on génère un atlas brut pré-converti côté outil externe ou si l'on autorise une unique crate de décodage PNG verrouillée dans `Cargo.lock`.
