# Référence Wynntils (Java) — Partie 1 : Core, Handlers, PUA/Fontes, Intégration Minecraft

Source : `/home/dev/wynntils-java-ref/common/src/main/java/com/wynntils/` (commit `4b6a683`, Minecraft **1.21.11**, chargeurs Fabric et NeoForge).
Les chemins sont relatifs à ce dossier. Rédigé par lecture du code, sans exécution ni capture en jeu. Les noms de classes et les littéraux sont repris du source.

---

## 0. Résumé des points structurants

- Quatre registres de singletons : `Managers` (infrastructure), `Handlers` (pont MC ↔ Wynncraft), `Models` (état du jeu), `Services` (le reste). Par-dessus : `Feature` / `Overlay` / `Function`.
- Tout passe par un **bus d'événements NeoForge** interne (`net.neoforged.bus`), alimenté par des mixins.
- Le décodage Wynncraft repose sur trois choses : la **fonte** (`Style.font`) du fragment, les **codepoints PUA** (BMP, U+E000–U+F8FF) et les **espacements** (plan supplémentaire autour de U+D0000).
- Les mêmes codepoints PUA sont réutilisés d'une fonte à l'autre et d'un segment à l'autre. Un glyphe seul n'identifie rien : il faut la fonte ou les espacements qui l'encadrent.

---

## 1. Architecture globale et cycle de vie

### 1.1 `core/WynntilsMod`

Point d'entrée commun (`MOD_ID = "wynntils"`, stockage sous `<gameDir>/wynntils/`).

`init(ModLoader, version, isDev, modFile)` s'exécute avant que les ressources soient disponibles :

1. `EventBusWrapper.createEventBus()`.
2. `registerComponents(...)` pour `Managers`, `Handlers`, `Models`, `Services`, dans cet ordre : par réflexion sur les champs, `registerEventListener` puis `Managers.Storage.registerStorageable`.
3. `Managers.Storage.initComponents()`.
4. `Managers.Download.initComponents(componentMap)` : chaque composant déclare ses données via `registerDownloads`.
5. `Managers.Url.loadUrls()`.
6. Événement `WynntilsInitEvent.ModInitFinished`.

`onResourcesFinishedLoading()` (I18n disponible) appelle une seule fois `initFeatures()` : `Managers.Feature.init()`, `Function.init()`, `Config.init()`, `Storage.initFeatures()`, `Services.Statistics.init()`.

Autres API : `postEvent` (renvoie `true` si annulé, capture toute exception), `postEventOnMainThread`, `registerListener`, `unregisterEventListener`, `reportCrash(CrashType, ...)`, `reloadAllComponentData()`.

**Isolation des pannes** : si une exception d'écouteur traverse une classe `com.wynntils.features.*`, `Managers.Feature.handleExceptionInEventListener` désactive la feature. Les annotateurs d'items fautifs sont retirés de la liste (`CrashType.ANNOTATOR`).

### 1.2 `core/components/`

| Classe | Rôle | Nom de stockage |
|---|---|---|
| `CoreComponent implements Storageable` | base, `registerDownloads`, `reloadData` | `<type>.<nomCamelCase>` |
| `ConfigurableCoreComponent` | ajoute les `Config<?>` | — |
| `Manager` | cœur sans connaissance de Wynncraft, `createProperty` | `manager.*` |
| `Handler` | MC → contenu Wynncraft quand la relation n'est pas 1:1 | `handler.*` |
| `Model` (configurable) | état et métadonnées du monde Wynncraft | `model.*` |
| `Service` (configurable) | services externes ou augmentations client | `service.*` |

Les dépendances passées au constructeur sont déclaratives (ordre d'amorçage).

- **Managers** : `SystemProperties`, `Net`, `Url`, `Download`, `Command`, `Config`, `Connection`, `CrashReport`, `CrowdSourcedData`, `Feature`, `Font`, `Function`, `Json`, `KeyBind`, `Notification`, `Persisted`, `Storage`, `TickScheduler`, `Upfixer`, `Atlas`, `Overlay`.
- **Handlers** : voir §2.
- **Models** (environ 80) : `Ability`, `AbilityTree`, `Account`, `Activity`, `Bank`, `Beacon`, `Bomb`, `Character`, `CharacterStats`, `Combat`, `CombatXp`, `Container`, `Dialogue`, `Emerald`, `Friends`, `Gear`, `Guild`, `Ingredient`, `Inventory`, `Item`, `Lootrun`, `Marker`, `Mount`, `Npc`, `Objectives`, `Party`, `Player`, `Profession`, `Quest`, `Raid`, `Shaman*`, `Spell`, `SpellCaster`, `StatusEffect`, `Territory`, `TradeMarket`, `War`, `WorldEvent`, `WorldState`, `WynnItem`, etc.
- **Services** : `ChatTab`, `Compatibility`, `Cosmetics`, `CustomModel`, `Destination`, `Discord`, `Favorites`, `Hades`, `ItemFilter`, `ItemRecord`, `ItemWeight`, `Leaderboard`, `LootrunPaths`, `MapData`, `Map`, `Ping`, `Poi`, `ResourcePack`, `Secrets`, `Statistics`, `Stopwatch`, `Update`, `Wiki`, `WynntilsAccount`, etc.

### 1.3 `core/consumers/`

**Features** (`features/`)
- `Feature extends AbstractConfigurable` : « ne doit jamais être une dépendance d'autre chose ». `Config<Boolean> userEnabled`, défaut par `ConfigProfile` via `ProfileDefault`, `onEnable`, `onDisable`, `onConfigUpdate`, `ConfigDependency` (`CUSTOMIZATION` / `FUNCTIONALITY`).
- `FeatureManager.init()` enregistre les features à la main, par régions : debug, chat, combat, commands, embellishments, inventory, map, overlays, players, redirects, tooltips, puis les suivantes. Sous-features via `@RegisterSubFeature`.
- Annotations `@RegisterKeyBind`, `@RegisterCommand`.

**Overlays** (`overlays/`)
- `Overlay.render(GuiGraphics, DeltaTracker, Window)` et `renderPreview`. `DynamicOverlay` (instances multiples avec id), `TextOverlay` (gabarit + `tick()`), `BarOverlay`, `ContainerOverlay`.
- `OverlayPosition` : ancre (`AnchorSection`), alignements, décalages. `OverlaySize`.
- `OverlayManager` : découverte par `@RegisterOverlay` et `@OverlayGroup` sur les champs de la feature, ordre de rendu par `RenderElementType`, écoute `TickEvent`, `RenderEvent.Pre/Post` (avec `receiveCanceled = true`), `DisplayResizeEvent`, `TitleScreenInitEvent.Post`.

**Functions** (`functions/`)
- `Function<T>.getValue(FunctionArguments)`, alias, arguments typés (`Argument`, `ListArgument`).
- Langage de gabarits : `TemplateParser` → `Template` (`LiteralTemplatePart`, `ExpressionTemplatePart`), `ExpressionParser`. `FunctionManager.doFormatLines(String)` produit des `StyledText[]`.

**Commandes** : `ClientCommandManager` (Brigadier, ajout des nœuds sur `CommandsAddedEvent`, interception par `handleCommand`).

### 1.4 `core/persisted/`

- `PersistedValue<T>` : `get()`, `store()`, `touched()`. Champs annotés `@Persisted`, métadonnées par réflexion (`PersistedManager`).
- `Config<T>` : défauts par profil (`DEFAULT`, `NEW_PLAYER`, `LITE`, `MINIMAL`, `BLANK_SLATE`), réinitialisation, analyse depuis chaîne, import/export JSON.
- `ConfigManager` : `config/<uuid>.conf.json`, `config/default.conf.json`, `config/global.conf.json` (copié pour un nouvel utilisateur). Clé `overlayGroups`.
- `Storage<T>` + `StorageManager` : `storage/<uuid sans tirets>.data.json`, écriture différée (`SAVE_INTERVAL = 10_000` ms), sauvegarde à la déconnexion, JSON « précieux » (`Managers.Json.savePreciousJson`).
- `upfixers/` : `UpfixerManager` applique des migrations (`config/*Upfixer`, `storage/*Upfixer`) et mémorise les appliquées sous `wynntils.upfixers`.

### 1.5 `core/text/`

**`StyledText`** : liste immuable de `StyledTextPart` avec les listes de `ClickEvent` et `HoverEvent`.
- `fromComponent` parcourt l'arbre à la main (DFS, héritage du style parent) et interprète les codes `§` contenus dans le texte. `fromString` lit la forme codée.
- Opérations : `getString(StyleType)`, `getStringWithoutFormatting`, `getMatcher` / `matches` / `find`, `split`, `substring`, `partition`, `replaceFirst` / `replaceAll`, `iterate`, `getNormalized`, `stripAlignment` (supprime les paires surrogates dont le haut est `\uDB00` ou `\uDAFF`), `getComponent`.

**Forme codée** (`PartStyle.asString`) :

| Syntaxe | Sens |
|---|---|
| `§0`–`§f`, `§k`–`§o`, `§r` | codes vanilla (une couleur réinitialise le style, mais la **fonte héritée est conservée**) |
| `§#rrggbbaa` | couleur hexadécimale |
| `§[n]` / `§<n>` | n-ième ClickEvent / HoverEvent |
| `§{fr:X}` | fonte ressource (code court ou identifiant complet) |
| `§{fas:atlas;sprite}` | sprite d'atlas |
| `§{fps:uuid;hat}` | tête de joueur |
| `§{sc:hex}` | couleur d'ombre |

**`StyleType`** (`includeBasicFormatting, includeEvents, includeShadowColors, includeFonts`) : `NONE`, `DEFAULT`, `INCLUDE_SHADOW_COLORS`, `INCLUDE_FONTS`, `INCLUDE_SPECIALS`, `INCLUDE_EVENTS`, `COMPLETE`.

**`FontLookup`** : table bidirectionnelle fonte ↔ code court.

### 1.6 `core/net/`

- `UrlManager` : `assets/wynntils/urls.json` embarqué (version 13 lue), copie en cache et version distante, fusionnés ; `UrlId` énumère les clés ; `UrlInfo` porte méthode (`GET`/`POST`), encodage (`NONE`, `CARGO`, `WIKI`), arguments `%{...}`, md5. Puis `UrlProcessingFinishedEvent`.
- `NetManager` : `download(...)` (vers cache, hash attendu optionnel) et `callApi(...)` → `Download` / `ApiResponse` (`NetResult`). User-Agent propre au mod.
- `DownloadManager` : graphe de dépendances (`DownloadRegistry`, `Dependency.simple/multi/complex`, `DownloadDependencyGraph`), 4 téléchargements parallèles par défaut, `DownloadEvent.Started/Completed/Failed`.
- `DownloadSource` : `CDN` (`cdn.wynntils.com/static/`), `GITHUB` (`Wynntils/Static-Storage`), `CUSTOM`.
- Données typiques : `dataStaticGear`, `dataStaticIngredients`, `dataStaticIdentificationKeys`, `dataStaticModelData`, `dataStaticTomes`, `dataStaticCharms`, `dataStaticAspects`, `dataStaticSets`, `dataStaticShinyStats`, `dataStaticMaps`, `dataStaticPlaces`, etc.

### 1.7 Bus d'événements, connexion, threads

- `EventBusWrapper` étend `EventBus` ; `register` ignore les objets sans `@SubscribeEvent`. En développement, il vérifie le thread selon `@EventThread(RENDER | IO | WORKER | ANY)` (sans annotation = `Render thread`).
- `MixinHelper.post` ne publie que si : connecté à Wynncraft, version compatible (`Services.Compatibility`) et joueur présent. `postAlways` publie sans filtre.
- `ConnectionManager` : hôte reconnu par `^(?:(.*)\.)?wynncraft\.(?:com|net|org)$` (sous-domaine absent = `play`). États `DISCONNECTED` / `CONNECTING` / `CONNECTED` ; événements `WynncraftConnectionEvent.*`. Le motif `disconnect.transfer` est ignoré.
- `TickSchedulerManager` : `scheduleLater(runnable, ticks)`, exécuté sur `TickAlwaysEvent` en priorité `HIGHEST`.

---

## 2. Les 11 Handlers (`handlers/`)

| Handler | Entrée | Sortie | Enregistrement par les Models |
|---|---|---|---|
| `actionbar` | `SystemMessageEvent.GameInfoReceivedEvent` | `ActionBarRenderEvent`, `ActionBarUpdatedEvent` | `registerSegment` |
| `bossbar` | `BossHealthUpdateEvent` | `BossBarAddedEvent` | `registerBar` |
| `chat` | `SystemMessageEvent.ChatReceivedEvent`, `TickEvent` | `ChatMessageEvent.Match` / `.Edit` | — |
| `command` | `TickEvent` | commandes envoyées | — |
| `container` | `MenuEvent`, `ContainerSetContent/SetSlot`, son, tick | callbacks de requête | — |
| `item` | paquets de slots, clics, entités | annotation sur `ItemStack` | `registerAnnotator` |
| `labels` | `SetEntityDataEvent`, `RemoveEntitiesEvent.Post` | `TextDisplayChangedEvent`, `EntityLabelEvent`, `LabelIdentifiedEvent`, `LabelsRemovedEvent` | `registerParser` |
| `particle` | `ParticleAddedEvent` | `ParticleVerifiedEvent` | `registerParticleVerifier` |
| `scoreboard` | événements scoreboard, `TickEvent` | `ScoreboardSegmentAdditionEvent`, `ScoreboardUpdatedEvent` | `addPart` |
| `tooltip` | appelé par les features | `List<Component>` | — |
| `wrappedscreen` | `MenuOpenedEvent.Post`, `ScreenClosedEvent.Post` | `WrappedScreenOpenEvent` | `registerWrappedScreen` |

### 2.1 `actionbar/ActionBarHandler`

1. `StyledText` du paquet. Vide → `ActionBarUpdatedEvent` avec liste vide.
2. **Sépare les coordonnées** : retire les parts de fonte `minecraft:hud/gameplay/default/top_right`.
3. Chaque `ActionBarSegmentMatcher.parse` cherche son motif (regex `find`) dans le texte **sans formatage** et rend un `ActionBarSegment(texte, start, end)`. Les trous deviennent des `FallbackSegment` (journalisés en dev).
4. `ActionBarUpdatedEvent` seulement si le paquet a changé ; `ActionBarRenderEvent` à chaque paquet.
5. Les consommateurs désactivent des segments (`setSegmentEnabled(Class, false)`) ou les coordonnées. Le handler découpe par index, en partant de la fin, et réécrit le message (`event.setMessage`).

C'est le mécanisme pour masquer une partie du HUD Wynncraft et la remplacer par un overlay.

### 2.2 `bossbar/BossBarHandler`

- Dispatch de `ClientboundBossEventPacket` (`add`, `remove`, `updateProgress`, `updateName`, `updateStyle`, `updateProperties`).
- `TrackedBar(List<Pattern>)` : correspondance **complète** (`matches`) sur le nom ; `onUpdateName(Matcher)`, `onUpdateProgress`, `updateValue(current, max)`.
- Annuler `BossBarAddedEvent` retire la barre et annule aussi ses mises à jour.
- Une barre à nom provisoire est reconnue plus tard par `updateName`.

Barres enregistrées (exemples de motifs) : `InfoBar`, `StreamerModeBar`, `SkipCutsceneBar`, `DeathScreenBar`, `AnnihilationSunBar`, `DamageBar`, `WarTowerBar`, `ParasiteOvertakenBar`, et les barres de capacité (`models/abilities/bossbars/`) :
- `§bMana Bank §3\[(\d+)/(\d+)\]`, `§cBlood Pool §4\[§c(\d+)%§4\]`, `§eFocus §6\[§e(\d+)/(\d+)§6]`, `§cCorrupted §4\[§c(\d+)%§4]`, `§bHoly Power §3\[§b(\d+)%§3\]`
- `MirrorImageBar` : `§dMirror Image: ` + U+E040 ; `DistortionBar` : U+E035 ; `OnTheBrinkBar` : U+E008 ; aussi `Commander`, `Mantra`, `Momentum`, `NightcloakKnives`, `Ophanim`.

### 2.3 `chat/ChatHandler` + `command/CommandHandler`

- Priorité `HIGHEST`. `RecipientType` déduit par regex (§3.5), sinon `INFO`.
- Journalise `[CHAT/<type>]` avec `§` → `&`.
- `ChatMessageEvent.Match` : lecture seule, `cancelChat()` (les autres écouteurs sont tout de même appelés). Puis `ChatMessageEvent.Edit` : réécriture.
- File d'envoi : 1 message toutes les **20 ticks**. `CommandHandler` : 1 commande toutes les **7 ticks** (`queueCommand`), `sendCommandImmediately` contourne. Les files ne tournent que si `Models.WorldState.onWorld()`.

### 2.4 `container/ContainerQueryHandler`

Lecture de menus serveur **sans les afficher**.
- `ScriptedContainerQuery.builder(nom)` : `then`, `conditionalThen`, `repeat`, `reprocess`, `execute`, `onError`.
- `QueryStep` : `useItemInHotbar`, `clickOnSlot`, `shiftClickOnSlot`, `clickOnMatchingSlot`, `sendCommand`, `runInSameContainer`, puis `expectContainer(Class<? extends Container>...)`, `verifyContentChange`, `accumulateSetSlotChanges(ticks)`, `processIncomingContainer`.
- Le handler **annule** `MenuOpenedEvent.Pre`, `ContainerSetContentEvent.Pre` et `SetSlot` (aucun écran ouvert côté client) et ferme avec `ServerboundContainerClosePacket`.
- Timeout `60` ticks, délai entre opérations `5` ticks (`NO_CONTAINER = -2`).

### 2.5 `item/ItemHandler`

- `ItemAnnotator.getAnnotation(ItemStack, StyledText nom)` : le **premier non nul gagne**. `GameItemAnnotator` (items réels) et `GuiItemAnnotator` (boutons de menu).
- L'annotation est stockée sur l'`ItemStack` (`ItemStackExtension` : `annotation`, `originalName`).
- `addSimplifiablePatterns` : ne garde que le groupe 1 du nom avant annotation.
- Ordre d'enregistrement (`ItemModel`) : `Gear`, `GearBox`, `Tome`, `Charm`, `Ingredient`, `Material`, `OuterVoidItem`, `UnknownGear`, `AbilityShard`, `Amplifier`, `Aspect`, `CorruptedCache`, `CraftedConsumable`, `CraftedGear`, `CrafterBag`, `DungeonKey`, `Emerald`, `EmeraldPouch`, `GatheringTool`, `Insulator`, `Mount`, `MultiHealthPotion`, `Potion`, `Powder`, `Rune`, `Simulator`, `TeleportScroll`, `Trinket`, `Ward`, puis les annotateurs GUI, puis `Misc` et `Fallback`.
- Événements écoutés (`HIGHEST`) : `SetSlotEvent.Pre`, `SetCarriedItemEvent`, `ItemStackSplitEvent`, `ContainerSetSlot/SetContent.Pre`, `SetEntityDataEvent` (items au sol et `ItemDisplay`).
- **Conservation d'annotation** : même item, dégâts et quantité égale à 1 (sauf `DIAMOND_SHOVEL` / `DIAMOND_PICKAXE`, skins), même nom normalisé, lore « souple » (au plus 3 lignes en plus, préfixe identique).
- **Items paginés** (`PagedItemProperty`, `PagedItemUpdateTracker`) : une demande de page est un clic `SWAP` bouton `40` ; fenêtre de 5 s. Clic droit avec une poudre : cible suivie pendant 5 s.

### 2.6 `labels/LabelHandler`

- `Display.TextDisplay` (Wynncraft 2.1) : sur `DATA_TEXT_ID`, tente les `LabelParser`, publie `TextDisplayChangedEvent.Text` (annulable, texte réécrivable dans le paquet).
- Anciennes étiquettes (armor stands) : `EntityLabelEvent.Changed` / `.Visibility` sur `DATA_CUSTOM_NAME(_VISIBLE)`.
- `LabelInfo(label, name, Location, entity)`, suivi par id d'entité ; purge au retrait ou au changement de monde.
- Parsers : `Damage`, `Kill`, `MobDebuffs`, `Npc`, `FastTravel`, `BossAltar`, `GatheringNode`, `CraftingStation`, `GatheringNodeHarvest`, `ShamanTotem`, `ShamanPuppet`, `ArcherCrow/Hound/Snake`, `BonusTotem`, `TimeTrial`, `WorldEventName/Countdown`, `GuildSeasonLeaderboard`.

### 2.7 `particle/ParticleHandler`

Les particules arrivent groupées et dans l'ordre ; `UnverifiedParticle` + `ParticleVerifier` valident la géométrie (`VERIFIED` / `UNVERIFIED` / `INVALID`). Un seul type : `ParticleType.LOOTRUN_TASK` (`ParticleTypes.FIREWORK`).

### 2.8 `scoreboard/ScoreboardHandler`

- Scoreboard Wynncraft : objectif commençant par `sb` ou `bf` et finissant par le pseudo (tronqué à 14). Son affichage est **annulé**.
- Après un tick sans paquet : reconstruction triée par score décroissant. Validité : pas de doublon, scores strictement décroissants, première ligne `À`, sections « en-tête + contenu + `À+` ».
- `ScoreboardPart` : `getSegmentMatcher().headerPattern()`, `onSegmentChange`, `onSegmentRemove`, `reset`.
- Recrée un objectif client `wynntilsSB` (titre `play.wynncraft.com`, 16 lignes, `BlankFormat`) avec les seules sections visibles (annuler `ScoreboardSegmentAdditionEvent` masque une section).

| Partie | En-tête |
|---|---|
| Suivi d'activité | `Tracked (.*):` |
| Lootrun | `Lootrun:` |
| Raid | `Raid:` |
| Objectifs quotidiens / guilde | `([★⭑] )?(Daily )?Objectives?:` / `([★⭑] )?Guild Obj: (.+)` |
| Groupe | `Party:\s\[Lv. (\d+)]` |
| Guerre / attaques | `War:` / `Upcoming Attacks:` |

### 2.9 `tooltip/TooltipHandler`

Ne parse pas : **reconstruit** les infobulles au style Wynncraft.
- Builders (`builders/`) : `Identifiable`, `CraftedGear`, `CraftedConsumable`, `Mount`, `Ingredient`, `Material`, `Powder`, `Rune`, `Ward`, `Aspect`, `Amplifier`, `Insulator`, `Simulator`, `DungeonKey`, `EmeraldPouch`, `EmeraldUnit`, `GatheringTool`.
- Composants (`components/`) : `HeaderStatsLine`, `IdentificationLine`, `RequirementsLine`, `PowderLine`, `DurabilityLine`, `SetBonusLine`, `LoreLine`, `PaginatorLine`.
- Mise en page : `sealed interface TooltipElement` (`TooltipLine`, `TooltipGrid`, `TooltipWrappedText`), `TooltipLayout.alignTooltip` aligne gauche/centre/droite en insérant des décalages `FontManager.calculateOffset`.

### 2.10 `wrappedscreen/WrappedScreenHandler`

Remplace visuellement un menu serveur par un écran du mod, le conteneur restant ouvert. `WrappedScreenHolder.getReplacedScreenTitlePattern()` sur le titre. Holders : `ContentBookHolder`, `GuildLogHolder`, `TradeMarketSearchResultHolder`, `TerritoryManagementHolder`.

---

## 3. PUA, fontes et glyphes

### 3.1 Espacements

| Forme UTF-16 | Codepoint | Avance |
|---|---|---|
| `\uDB00\uDC00` | U+D0000 | 0 px |
| `\uDB00\uDC00 + n` | U+D0000 + n | +n px |
| `\uDAFF\uDFFF` | U+CFFFF | −1 px |
| `\uDAFF\uDFxx` | U+D0000 − n | −n px |

`FontManager.calculateOffset(actuel, cible)` rend le caractère `U+D0000 + (cible − actuel)`. Exemples : `\uDB00\uDC02` = +2, `\uDAFF\uDFFC` = −4. Fontes porteuses : `minecraft:space`, `CommonStyles.SPACE`.

En Rust : travailler sur des `char` (codepoints), pas sur des surrogates. Dans une regex Java, ces paires comptent pour un seul codepoint.

### 3.2 Fontes déclarées

**Codes `FontLookup`** (`FontManager.registerFontsForLookup`) : `d` = `minecraft:default`, `cp` = `minecraft:chat/prefix`, `g{t,c,b}{l,m,r}` = `minecraft:hud/gameplay/default/{top,center,bottom}_{left,middle,right}`, `s..` = idem pour `hud/selector/default/`.

**`CommonFonts`** (namespace `minecraft`) : `chat/tile`, `common`, `language/five`, `merchant`, `offset/wynncraft_quad/12`, `profession`, `space`, `tooltip/{divider, page, socket}`, `tooltip/attribute/sprite`, `tooltip/emblem/{frame, sprite}`, `tooltip/identification/major`, `tooltip/requirement/{frame, sprite}`.
Namespace `wynntils` : `language/wynncraft`, `tooltip/icons`, `tooltip/divider`, `time_trials`.
Ailleurs : `banner/{box,flag,pill,ribbon,symbol}`, `tooltip/banner`, `tooltip/identification/meter`, `marker` (`BeaconModel`), `hud/dialogue/…`, `wynntils:coordinates`, `wynntils:prefix`, atlas `items` + sprites `wynn/gui/content_book/*_active`.

**Fontmaps** (`assets/wynntils/fontmaps/*.json`, format `{fontId, glyphs{clé: caractère}}`, chargées en `RegisteredFont` / `FontEntry`) :

| Fontmap | fontId | Contenu |
|---|---|---|
| `wynncraft_banner_{box,flag,pill,ribbon}` | `banner/*` | `a_foreground` = U+E000, b = E001, …, plus `_background`, `left_edge`, `right_edge`, `space` |
| `wynncraft_banner_symbol` | `banner/symbol` | `star_foreground` E000, `star_background` E001, `left_edge` E060, `space` E061, `right_edge` E062 |
| `wynncraft_tooltip_banner` | `tooltip/banner` | paires fond E00x / avant F00x : emerald 0, active_flame 1, untradable 2, quest 3, inactive_flame 4, reroll 5, earth 6, puis thunder, water, fire, air |
| `wynncraft_tooltip_identification_meter` | `tooltip/identification/meter` | 36 crans (`STAGES`) à partir de U+F000 |
| `wynncraft_keybinds` | `keybind` | F000 clic gauche, F001 droit, F002 milieu, F003 Échap, F004 Maj, F005 F, F006–F00F chiffres, F014 + |
| `wynntils_five` | `wynntils:five` | a/A = U+E040, b = E041, … (`FancyFont`) |
| `wynntils_{keybinds,coordinates,mount_trait,time_trials}` | `wynntils:*` | fontes propres au mod |

Note : `registerFontMaps` s'interrompt (`return`) à la première fontmap manquante ou invalide.

**Bannières** (`AbstractBannerFont`) : texte en deux couches, fond (`left_edge`, puis `x_background` + `\uDAFF\uDFFF`, puis `right_edge`), décalage, avant-plan `x_foreground`. `decodeForeground` inverse la table. Exemple brut : `\uE060\uDAFF\uDFFF … \uE062`.

**`WynnFont.asBackgroundFont`** : fond `\uE00F`, recul `\uE012`, bords (gauche, droite) : PILL E010/E011, BOX E00C/E00D, FLAG E00A/E00B, RIBBON E008/E009, recul de bord `\u2064`.

### 3.3 Barre d'action : segments

Notation : `N(x)` = espacement négatif littéral. Tous les matchers travaillent **sans vérifier la fonte**, sauf coordonnées et dialogue.

**Vie et mana (texte)** — `AbstractTextSegmentMatcher`
- Chiffres U+E010–E01F → `0123456789 k m b t . /` (dans cet ordre).
- Séparateurs : `\uDAFF\uDFFF` entre caractères, `\uDB00\uDC02` autour du `/`. Motif `.(?<value>[...]+).` puis `(\d+[kmbt]?)/(\d+[kmbt]?)`.
- `HealthTextSegment` : commence par un espacement **négatif** (`\uDAFF..`) et finit par un **positif** (`\uDB00..`). `ManaTextSegment` : l'inverse.

**Vie (barre)** — `HealthBarSegmentMatcher` : fond `\uDAFF\uDF9C` + U+E029/E039/E049/E059/E069 ; 10 cases dans U+E020–E028, E030–E038, E040–E048, E050–E058 ; fin `\uDB00\uDC20` (normale) ou `\uDAFF\uDFBC\uE069\uDB00\uDC1B` (surbrillance).

**Mana (barre)** — `ManaBarSegmentMatcher` : fond `\uDB00\uDC1C\uE089`, 10 cases U+E080–E088, espacement final `\uDAFF\uDFA6`.

**Niveau** — `LevelSegmentMatcher` : chiffres U+E000–E009 (`c - E000`), séparateur `\uDAFF\uDFFE`, encadrés d'espacements négatifs, 6 éléments au plus.

**Hexagone central (sprint / souffle)** — `AbstractMeterSegmentMatcher` : `START valeur END`, normal `\uDAFF\uDFF4` … `\uDAFF\uDFF3`, ultime `\uDAFF\uDFE8` … `\uDAFF\uDFE7`.

| Matcher | Plage |
|---|---|
| `MeterBar` (25 crans) | plein E090, vide E091 ; sprint **E0A0–E0B8** ; souffle **E0C0–E0D8** |
| `MeterEdgeAnimation` | E092–E095 |
| `MeterTransition` | E0E0–E0E4, types E0F0–E0F5 |
| `UltimateMeterBar` (32 crans) | sprint E4F0–E50F ; souffle E510–E52F |
| `UltimateMeterTransitionFromNormal` / `ToBar` | E190–E197 / E198–E19C |

**Expérience** — `\uDAFF\uDFA7` + un glyphe + `\uDAFF\uDFA5` : combat U+E110–E144, métier U+E150–E184.

**Poudre spéciale** — début `\uDAFF\uDFEF\uDAFF\uDFFF\u0001` ou `\uDAFF\uDFF0`, fin `\uDAFF\uDFEE` ou `\uDAFF\uDFEF` ; vide E010 ; plages E020–E029, E030–E039, E040–E049, E050–E059, E060–E069 (une par élément).

**Hotbar** — chaîne fixe `\uDAFF\uDF98\uE00A\uDAFF\uDFFF\uDAFF\uDF98`.

**Sorts**
- `SpellInputsSegmentMatcher` : `\uDAFF\uDFE0` A ` \uE106 ` B ` \uE106 ` C `\uDAFF\uDFE0`. Gauche E100/E103, droit E101/E104, vide E102/E105.
- `SpellCastSegmentMatcher` : `.<Nom> Cast!( -<n> <icône>){0,2}.` ; mana U+E531, vie U+E530.
- `UltimateTypeSegmentMatcher` : `\uDAFF\uDFF0` g `\uDAFF\uDFEF` ; 15 plages de 22 glyphes, de E300–E315 à E4C0–E4D5 par pas de 0x20 ; classe = `index % 3`, charge sur 22.
- `UltimateReadyActivate` : `\uDAFF\uDFFA\uE4E0\uDAFF\uDFF6` (« appuyer sur F »). `UltimateReadyTransition` : `\uDAFF\uDFE0` [E200–E21D] `\uDAFF\uDFDF`.

**Monture** — `MountTraitsSegmentMatcher` : icônes E060 (énergie) et E061 (robustesse) ; barres E000–E02E et E030–E05E, valeur = `47 − (cp − base)`.

**Sélection / création de personnage**
- `\uE000 Left-Click to play … \uE001 Right-Click to switch`.
- `\uE000 Left-Click to select … \uE002 Scroll up/down to browse (… \uE001 Right-Click to return)?`
- Carte de classe `\uDAFF\uDF8C\u0001([\uE000-\uE004])\uDB00\uDC0A`.
- Modes de jeu `[E020–E024]+(…)\uDB00\uDC27`. Niveau E030–E039, séparateur `\uDAFF\uDFFE`.

**Contre-la-montre** — temps `\uE000` (début `…\u0001`), checkpoints `\uDB00\uDC20\u0001\uE001 n/m`, temps intermédiaire `\uDB00\uDC2E\u0001`.

**Dialogue** — `DialogueSegmentMatcher` **filtre par fonte** `hud/dialogue/…` (hors `effect/fade`) : `/body_` = texte, `/choice` = choix, `text/control` = Maj requise. `\uDAFF` + caractère suivant = repositionnement (remplacé par une espace).

**Autres** — garde-robe : « Character Wardrobe » avec `\uDAFF\uDFFE` entre lettres. Version : `DEV` ou `vX.Y.Z_R( BETA)?` (`services/athena`).

### 3.4 Lore et infobulles (`models/wynnitem/parsing/WynnItemParser`)

**Découpage** : une ligne dont la dernière part est en fonte `tooltip/divider` sépare les blocs (en-tête, exigences, stats, poudres, lore).

| Élément | Motif / glyphe |
|---|---|
| Rareté | ligne commençant par `\uDB00\uDC26`, couleur `§[5bcdef]` (sinon NORMAL) |
| Restriction | dernier caractère de la ligne de rareté = `untradable_foreground` / `quest_foreground` |
| Vie / DPS | `§#xxxxxxxx+N§f Health` / `…N§f DPS` |
| Vitesse | `\uE007§7 <nom> §8(x.y hits/s)` |
| Dégâts / défenses | sprite U+E000–E005 / E000–E004 (`DamageType.fromTooltipSprite`) ; section `§7Elemental Defences` |
| Durabilité | `§8\uE023\uDAFF\uDFF7… Durability a/b` |
| Exigences | `§f\uE006` ou `\uE007` (remplie ou non) `\uDAFF\uDFFF Combat Level / Class Type / Quest` ; compétences E005/E006/E007 ×5 |
| Identification | `§#acfac6ff` ou `§#faacacff` + valeur, unité `%`, ` tier`, `/3s`, `/5s` ; jauge U+E000–E023 ou `\uDB00\uDC09` |
| Reroll | bannière `\uE060` chiffres E050–E059 `\uE062`, puis `\uE005§f\uDAFF\uDFF6\uF005` |
| Set | bannière « SET » (E060 E042 E034 E043 E062), nom décodé par `BannerBoxFont.decodeForeground` sur les fragments `§0` ; puis `n/m` |
| Shiny | `§f\uE04F\uDAFF\uDFFF§#… <stat> §f<valeur>` |
| Major ID | en-tête `§#……\uE000\uDB00\uDC02<nom>:` |
| Poudres | titre « powder sockets » en bannière, puis Earth/Thunder/Water/Fire/Air + rang I–III |
| Page | fonte `tooltip/page`, U+E000 ; la page courante est l'occurrence préfixée `§#ffea80ff` |
| Emblème | contenu de la part en fonte `tooltip/emblem/sprite` |
| Métier (palier) | 1 à 3 `\uE000` colorés sur la ligne `\uDB00\uDC26` |

Nom d'item (builders) : `§f\uDAFF\uDFF0.\uDAFF\uDFCF§#00eb1cff.§f\uDB00\uDC05§[5bcdef](Shiny )?<nom>` (cadre d'emblème, sprite, puis nom).
`ItemEmblemSprite.getSpriteCode` : `base + (ordinal/9)*0x10 + ordinal%9`, base E000 (F000 décalé).

### 3.5 Chat

| Canal | Signature |
|---|---|
| GLOBAL / LOCAL | `§7` / `§f` + 2 glyphes E040–E059 + 1 à 3 glyphes E060–E069 (badges rang/niveau) |
| GUILD | `§b` + bloc `…\uE006…\uE002` |
| PARTY | `§e` + `…\uE005…\uE002` |
| PRIVATE | `§#ddcc99ff` + `…\uE007…\uE002`, avec `\uE003` comme flèche |
| SHOUT | `§#bd45ffff` + `…\uE015…\uE002`, `shouts:` |
| PETS | `§6` + `…\uE016…\uE002` |
| GAME_MESSAGE | `^§7[A-Z0-9].*` |

Chaque préfixe accepte la forme de continuation `\uDAFF\uDFFC\uE001\uDB00\uDC06`.
- `StyledTextUtils.unwrap` : retire le retour à la ligne serveur (`\n` + préfixe de continuation) et l'espace injectée.
- `CHAT_PREFIX_FIRST_LINE` = `\uDAFF\uDFFC\uE100\uDAFF\uDFFF\uE002\uDAFF\uDFFE ` (fonte `wynntils:prefix`).
- Surnoms : survol `'s real name is <pseudo>`. Coordonnées : `[x, y, z]`.
- Variantes hors canaux, forme « glyphe + E002 ou E001 » : `BombModel` (E01E, E014), `MessageFilterFeature` (E01B, E00A), `CharacterPhysicalModel` (E008).

### 3.6 Titres de conteneurs (`models/containers/containers/`)

Chaque `Container` compare `screen.getTitle().getString()` à un motif **espacement + glyphe** (l'image de fond du menu).

| Menu | Titre |
|---|---|
| AccountBank / CharacterBank / BlockBank / IslandBank / MiscBucket / Bookshelf | `\uDAFF\uDFF0\uE00F\uDAFF\uDF68` + `\uF000` / `F001` / `F002` / `F003` / `F004` / `F005` |
| TradeMarket Filters / Home / Order / Trades / Sell / Buy | `\uDAFF\uDFE8` + E010 / E011 / E012 / E013 / E014(.+)? / E015.+ |
| Identifier / Augments | `\uDAFF\uDFF8` + E018 / E019 |
| BlacksmithSell / Repair | `\uDAFF\uDFF8` + E016 / E017 |
| CraftingStation | `\uDAFF\uDFF8\uE053\uDAFF\uDF80` + F041–F048 (métier) |
| AbilityTree / Reset / Aspects | `\uDAFF\uDFEA` + [E000 E057] / E001 / E002 |
| CharacterInfo / Selection / Creation | `\uDAFF\uDFDC\uE003` / `\uDAFF\uDFD5\uE01F` / `\uDAFF\uDFD0\uE025` |
| ContentBook / MasteryTomes / MountFeeder | `\uDAFF\uDFEE\uE004` / `\uDAFF\uDFDB\uE005` / `\uDAFF\uDFED\uE058` |
| Lootrun reward / Raid start / reward / preview | `\uDAFF\uDFF2\uE00A` / `\uDAFF\uDFE1\uE00C` / `\uDAFF\uDFEA\uE00E` / `\uDAFF\uDFEA\uE00D\uDAFF\uDF6F.` |
| PartyFinder | `\uDAFF\uDFE0[\uE041-\uE051]` |
| Store / StorePage / Cosmetic / Scrap | préfixes `\uDAFF\uDFF4\uE02C`, `…\uE02D`, `\uDAFF\uDFF8[\uE030-\uE033]\uDAFF\uDF80` (aperçu F029), `\uDAFF\uDFE8\uE037…` |

`ContainerModel` détermine le conteneur courant sur `MenuOpenedEvent.Pre` et `ScreenInitEvent.Pre`.

---

## 4. Intégration Minecraft (`mc/mixin/`, `mc/event/`, `mc/extension/`)

Liste client : `common/src/main/resources/wynntils*.mixins.json`. Environ 120 fichiers d'événements dans `mc/event/`.

### 4.1 Réseau, paquets, connexion

| Mixin | Points → événements |
|---|---|
| `ConnectionMixin` | `channelRead0` → `PacketEvent.PacketReceivedEvent` ; `sendPacket` → `PacketSentEvent`, `ContainerClickSentEvent` ; `disconnect` → `ConnectionEvent.DisconnectedEvent` |
| `ClientPacketListenerMixin` | voir ci-dessous |
| `ClientCommonPacketListenerImplMixin` | `ServerResourcePackEvent.Load`, `DisconnectedEvent` |
| `ConnectScreenMixin` | `ConnectionEvent.ConnectingEvent` |
| `DownloadedPackSourceMixin`, `PackRepositoryMixin` | contrôle du pack de ressources |

`ClientPacketListenerMixin` :
- **Menus** : `handleOpenScreen` (`MenuOpenedEvent.Pre/Post`), `handleContainerClose`, `handleContainerContent` / `SetSlot` (`Pre/Post`).
- **Joueurs** : `handlePlayerInfoUpdate/Remove`, `handleTabListCustomisation`, `handleSetPlayerTeamPacket`, `handleMovePlayer` (`PlayerTeleportEvent`).
- **HUD serveur** : `setTitleText`, `setSubtitleText`, scoreboard (`AddObjective`, `SetScore`, `ResetScore`, `SetDisplayObjective`).
- **Monde** : `handleAddEntity`, `EntityPositionSync`, `SetEntityData` (`ModifyArg`, contenu modifiable), `RemoveEntities`, `SetEntityPassengers`, `SetSpawn`, `LevelChunkWithLight`, `ParticleEvent`, `SoundEvent`.
- **Divers** : `handleLogin`, `handleCommands`, `CommandSuggestions`, `PongResponse`, `ItemCooldown`, mob effects, advancements.
- **Sortant** : `sendChat`, `sendCommand`, `sendUnattendedCommand`.

**Anomalie relevée dans `ConnectionMixin.handleReceivePacket`** : les sous-paquets d'un `ClientboundBundlePacket` reçu sont publiés en `PacketSentEvent` (et non `Received`), et `original.call` reçoit le paquet d'origine, donc un filtrage partiel du bundle est sans effet (seule l'annulation totale agit). Ne pas reproduire.

### 4.2 HUD

`GuiMixin` : `RenderEvent.Pre/Post` autour de `render`, et `Pre` par élément (`renderCameraOverlays`, `renderCrosshair`, `renderSelectedItemName`, `renderBossOverlay`, `renderScoreboardSidebar`, `renderOverlayMessage` avec `Post`, `renderTitle`, `renderChat`, `renderTabList`) ; `HotbarSlotRenderEvent.Pre/CountPre/Post`.
`BossHealthOverlayMixin.update` → `BossHealthUpdateEvent`.

### 4.3 Écrans et conteneurs

| Mixin | Points |
|---|---|
| `MinecraftMixin.setScreen` | `ScreenOpenedEvent` / `ScreenClosedEvent` (`Pre`/`Post`) |
| `ScreenMixin` | `ScreenInitEvent`, `TitleScreenInit/RebuildEvent`, `PauseMenuInitEvent` |
| `AbstractContainerScreenMixin` | `ContainerRenderEvent`, `ContainerLabelRenderEvent`, `SlotRenderEvent.Pre/Post`, `InventoryKeyPressEvent`, `InventoryMouseClickedEvent`, drag/release, `ContainerCloseEvent` |
| `AbstractContainerMenuMixin` | `ItemSwapHandsEvent`, `SetCarriedItemEvent` |
| `ChestMenuMixin` | `ChestMenuQuickMoveEvent` |
| `SlotMixin.set` | `SetSlotEvent.Pre/Post` |
| `AbstractRecipeBookScreenMixin` | `RecipeBookButtonCreateEvent` |
| `ProgressScreenMixin`, `EditBoxMixin` | `LoadingProgressEvent`, `EditBoxInsertEvent` |

### 4.4 Infobulles et items

- `GuiGraphicsMixin` : `ItemTooltipRenderEvent.Pre` (`setTooltipForNextFrame`), `ItemCountOverlayRenderEvent`, `ItemCooldownRenderEvent`.
- `ItemStackMixin` : `ItemStackSplitEvent`, `ItemTooltipFlagsEvent` ; porte `ItemStackExtension`.
- `DataComponentHolderMixin.get` → `DataComponentGetEvent.{CustomModelData, DyedItemColor, EnchantmentGlintOverride, PotionContents}`.
- `ItemStackRenderStateMixin`, `ItemStackLayerRenderStateMixin` (`GroundItemEntityTransformEvent`), `ItemEntityRendererMixin`.

### 4.5 Entrées et actions

- `KeyboardHandlerMixin.keyPress` → `KeyInputEvent`, `KeyMappingEvent`. `MouseHandlerMixin` → `MouseScrollEvent`, `KeyMappingEvent`.
- `OptionsMixin.load` (raccourcis du mod).
- `MultiPlayerGameModeMixin` : `ContainerClickEvent`, `UseItemEvent`, `PlayerInteractEvent.{RightClickBlock, Interact, InteractAt}`, `PlayerAttackEvent`, `DestroyBlockEvent`, `ChangeCarriedItemEvent`.
- `LocalPlayerMixin` : `DropHeldItemEvent`, `LocalSoundEvent.Player`, `SetLocalPlayerVehicleEvent`.
- `MinecraftMixin` : `TickEvent` / `TickAlwaysEvent`, `DisplayResizeEvent`, `ArmSwingEvent` (`startAttack`), `SetCameraEntityEvent`, `ServerResourcePackEvent.Clear`, `getMainRenderTarget`, `close`. `LivingEntityMixin.drop` → `ArmSwingEvent`.

### 4.6 Chat

- `ChatListenerMixin.handleSystemMessage(Component, boolean overlay)` : **point d'entrée unique** du chat (`ChatReceivedEvent`) et de la barre d'action (`GameInfoReceivedEvent`), message remplaçable ou annulable.
- `ChatComponentMixin` / `ChatComponentTextMixin` : `AddGuiMessageLineEvent`, `ChatComponentRenderEvent.{Pre, Translate, Background, Text}`, `ChatScreenCreateEvent`.
- `ChatScreenMixin` : `ChatScreenKeyTypedEvent`, `ChatComponentClickedEvent`, `ChatScreenSendEvent`.
- `GuiMessageMixin`, `GuiMessageLineMixin` (extensions), `CommandSuggestionsMixin`, `ClientSuggestionProviderMixin`.

### 4.7 Monde, entités, rendu 3D

- `LevelRendererMixin` : `RenderLevelEvent.Pre/Post`, `SubmitCustomGeometryEvent` (faisceaux, waypoints).
- `EntityRendererMixin` (`EntityNameTagRenderEvent`), `AvatarRendererMixin` (`PlayerNametagRenderEvent`), `LivingEntityRendererMixin` (`PlayerRenderEvent`, `RenderTranslucentCheckEvent.Body`, `GetCameraEntityEvent`), `NameTagFeatureRendererStorageMixin` (opacité, échelle), `EntityRenderStateMixin`.
- Couches : `CapeLayer`, `CustomHeadLayer`, `HumanoidArmorLayer`, `WingsLayer` → `PlayerRenderLayerEvent`.
- `ClientLevelMixin` (`PlayerJoinedWorldEvent`), `EntityLookupMixin` (`AddEntityLookupEvent`), `EntityMixin` et `SoundManagerMixin` (sons), `ScoreboardMixin` (`PlayerTeamEvent`), `BlockBehaviourMixin` (`BlockRenderShapeEvent`), `DimensionTypeMixin` (lumière ambiante).

### 4.8 Démarrage et accesseurs

`MainMixin`, `AtlasManagerMixin`, `ResourceLoadStateTrackerMixin` (fin de rechargement), `CrashReportMixin`.
Accesseurs : `ChatScreen`, `ClientboundBossEventPacket`, `ClientboundPlayerInfoUpdatePacket`, `ClientboundSetPlayerTeamPacket`, `LerpingBossEvent.targetPercent`, `Minecraft` (fps, font), `Options`.

### 4.9 Ce que Wynntils exige réellement du moteur

Cette section est une synthèse pour le portage (interprétation, pas un énoncé du code).

**Indispensable au parsing**
1. Chat et barre d'action : composant complet **avec fontes et couleurs**, remplaçable et annulable.
2. Paquets bossbar, scoreboard/objectifs, titres, tab list.
3. Ouverture, titre, contenu, slot et fermeture de conteneur ; `ItemStack` avec nom et lore ; clics sortants.
4. Métadonnées d'entité (TextDisplay, nom custom, item), apparition et retrait.
5. Particules, sons, tick, identité du serveur.

**Indispensable à l'action** : envoi de chat, commandes et clics de conteneur, avec limitation de débit ; annulation d'ouverture d'écran (requêtes silencieuses).

**Indispensable à l'affichage** : dessin HUD après chaque élément vanilla avec possibilité de masquer chacun ; surcouche de slots et d'infobulles ; capture clavier et souris dans les écrans ; géométrie monde ; mesure de largeur de texte avec la fonte du pack serveur (nécessaire aux alignements).

**Cosmétique** (différable) : couches de joueur, opacité et échelle des noms, lumière ambiante, forme de blocs, atlas.

**Contrainte** : les glyphes dépendent du pack de ressources Wynncraft. Une mise à jour du pack peut changer les codepoints et les espacements sans changer le texte visible. Garder ces constantes centralisées et les vérifier sur un dump en jeu.
