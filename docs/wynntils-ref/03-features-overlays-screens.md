# Wynntils (Java) : référence technique, partie 3 : Features, Overlays, Screens/Widgets

Source : `wynntils-java-ref/common/src/main/java/com/wynntils/` (préfixe `com.wynntils` omis). Libellés tirés de `assets/wynntils/lang/en_us.json`.

**Méthode et limites.** Les classes centrales (moteur d'overlays, recherche conteneur/filtre d'objets, Bulk Buy, Item Lock, Quick Search, snapping HUD, ChatTabs) ont été lues. Pour les autres écrans, la lecture s'est faite par extraction ciblée (entrées clavier/souris, configs, libellés) et par les fichiers de langue. Les descriptions d'une ligne viennent souvent du fichier de langue, pas d'une lecture de la classe. Les coordonnées de rendu au pixel des écrans non cités ne sont pas relevées.

## 0. Architecture commune

- `core.consumers.features.Feature` (extends `AbstractConfigurable`) : activation par profil (`ProfileDefault`), options `@Persisted Config<T>` / `HiddenConfig<T>`, `@RegisterKeyBind`, `@RegisterOverlay`, `@OverlayGroup`, `@SubscribeEvent`. Catégorie UI via `@ConfigCategory(Category.X)`.
- Profils (`ConfigProfile`) : `DEFAULT, NEW_PLAYER, LITE, MINIMAL, BLANK_SLATE`.
- Raccourcis : `core.keybinds.KeyBindDefinition`, `create(Runnable)` ou `create(Consumer<Slot>)` (action sur le slot survolé).
- Écrans : `core.consumers.screens.WynntilsScreen`, bases dans `screens.base` (`TextboxScreen`, `WynntilsPagedScreen`, `WynntilsListScreen`, `WynntilsGridLayoutScreen`, `WynntilsContainerScreen`, `TooltipProvider`).
- Widgets de base (`screens.base.widgets`) : `WynntilsButton`, `BasicTexturedButton`, `TextInputBoxWidget`, `SearchWidget`, `ItemSearchWidget`, `ItemSearchHelperWidget`, `ItemFilterUIButton`, `ColorPickerWidget`, `FilterButton`, `SortOrderWidget`, `PageSelectorButton`, `ReloadButton`, `BackButton`, `InfoButton`, `WynntilsCheckbox`.
- Conteneurs : `Models.Container.getCurrentContainer()` renvoie un objet typé avec des interfaces de capacité (`SearchableContainerProperty`, `FullscreenContainerProperty`, `PersonalStorageContainer`).

## 1. Inventaire des Features (`features`)

### Racine
| Feature | Rôle |
|---|---|
| `DiscordRichPresenceFeature` | Rich Presence (lieu, personnage, monde ; coupée en stream) |
| `ExtendedSeasonLeaderboardFeature` | Données en plus sur le classement de saison, guilde surlignée |
| `HideCrosshairInCutscenesFeature`, `HideTripwiresFeature` | Masque le viseur en cinématique ; tripwires invisibles (Sodium) |
| `LootrunFeature` | Affiche les chemins de lootrun (monde et carte), notes, couleurs |
| `TerritoryDefenseMessageFeature` | Message de défense à l'attaque d'un territoire |
| `ValuableFoundFeature` | Sons et messages « dry streak » sur butin de valeur |

### `features.chat`
| Feature | Rôle |
|---|---|
| `BombBellRelayFeature` | Relaie une alerte de bombe au groupe ou à la guilde (touches) |
| `ChatCoordinatesFeature` | Coordonnées cliquables qui posent la boussole |
| `ChatItemFeature` | Partage d'objets encodés : F5 partager, F6 sauver, ouverture de l'Item Record |
| `ChatMentionFeature` | Surligne et sonne sur mention, alias |
| `ChatTabsFeature` | Onglets de chat (§3.6) |
| `ChatTimestampFeature` | Horodatage (`HH:mm:ss`) |
| `DeathCoordinatesFeature` | Coordonnées de mort dans le chat |
| `InputTranscriptionFeature` | `<<texte>>` en gavellian, `[[texte]]` en wynnic |
| `MessageFilterFeature` | Masque bienvenue, infos système, level-up, party finder |
| `RemoveWynncraftChatWrapFeature` | Retire le retour à la ligne imposé par le serveur |
| `RevealNicknamesFeature` | Révèle les pseudos réels |

### `features.combat`
| Feature | Rôle |
|---|---|
| `AbbreviateMobHealthFeature` | PV des mobs abrégés |
| `AutoAttackFeature` | Attaque répétée tant que la touche est tenue |
| `ChestBlockerFeature` | Empêche de fermer un coffre de récompense contenant des objets de valeur |
| `ContentTrackerFeature` | Waypoint et son pour le contenu suivi |
| `CustomLootrunBeaconsFeature` | Waypoints sur les balises de lootrun prédites |
| `HealthPotionBlockerFeature` | Bloque la potion au-dessus d'un seuil (95 %) |
| `HideLabelsFeature` | Masque les libellés de dégâts et de kill |
| `InvertAttackKeybindsFeature` | Inverse attaque et sort par classe (archer inversé par défaut) |
| `LowHealthVignetteFeature` | Vignette sous 25 % de PV |
| `MountKeybindFeature` | Monter (R) |
| `MythicBoxScalerFeature` | Agrandit les box mythiques au sol |
| `PreventTradesDuelsFeature` | Bloque échanges et duels en combat |
| `QuickCastFeature` | Sorts par touche (Z X C V), délais entre clics, correction de lag |
| `RangeVisualizerFeature` | Cercles de portée (Major IDs, gambits) |
| `ShamanTotemTrackingFeature` | Surbrillance des totems |
| `SpellCastVignetteFeature` | Vignette au lancer |
| `TokenTrackerBellFeature` | Son quand assez de jetons |

### `features.commands`
`AddCommandExpansionFeature` (autocomplétion), `CommandAliasesFeature`, `CustomCommandKeybindsFeature` (6 touches, non liées), `FilterAdminCommandsFeature`.

### `features.debug`
`AbilityTreeDataDumpFeature`, `ContentBookDumpFeature`, `FunctionDumpFeature`, `ItemDebugTooltipsFeature`, `LogItemInfoFeature`, `MappingProgressFeature`, `PacketDebuggerFeature`, `PlayerInfoFooterDebuggerFeature`, `TextureRecorderFeature`.

### `features.embellishments`
`ApplyWeaponSkinFeature`, `WarHornFeature`, `WybelSoundFeature`, `WynntilsCosmeticsFeature`.

### `features.inventory`
| Feature | Rôle |
|---|---|
| `ContainerSearchFeature` | Recherche et auto-pagination (§3.1) |
| `ItemHighlightFeature`, `ItemLockFeature`, `InventoryEmeraldCountFeature` | §3.3 |
| `ItemFavoriteFeature` | Favoris et blocage de fermeture de coffre (§3.3) |
| `ItemTextOverlayFeature` | Texte sur l'icône : tiers (powder, amplificateur, aspect, outil, pouch), charges de parchemin, clés, skill points, montures, marqueurs de roll |
| `DurabilityOverlayFeature` | Barre ou arc de durabilité (inventaire et hotbar) |
| `ExtendedItemCountFeature` | Info (niveau, charges) à la place du compte d'objets |
| `UnidentifiedItemIconFeature` | Icône sur les objets non identifiés ou révélés |
| `EmeraldPouchFillArcFeature`, `EmeraldPouchHotkeyFeature`, `IngredientPouchHotkeyFeature` | Arc de remplissage, ouverture des pouches |
| `GuildBankHotkeyFeature` | Banque de guilde (P) |
| `ItemScreenshotFeature` | Capture du tooltip (F4), presse-papiers, option disque |
| `LootchestTextFeature` | Templates de texte sur les coffres (`{chest_opened}`, `{dry_streak}`) |
| `PersonalStorageUtilitiesFeature` | Noms de pages de banque, saut rapide (§3.2) |
| `DisableRecipeBookFeature`, `HideAttackCooldownFeature`, `HideSwapItemAnimationFeature` | Nettoyage visuel |

### `features.map`
| Feature | Rôle |
|---|---|
| `MainMapFeature` | Carte (M), nouveau waypoint (B), POI personnalisés, seuils de zoom par type, joueurs distants |
| `MinimapFeature` | Minimap, zoom avec `=` et `-` |
| `GuildMapFeature` | Carte de guilde (J) |
| `BeaconBeamFeature` | Faisceau au waypoint |
| `WorldWaypointDistanceFeature` | Marqueur à l'écran avec distance, borné aux bords, retrait auto optionnel à 20 blocs, distance max 5000 |

### `features.overlays`
Chaque Feature déclare un ou plusieurs overlays (§2) : `AbilityCooldowns`, `AnnihilationSun`, `ArcherBeastTracker`, `ArrowShieldTracker`, `BombBell`, `BonusTotemTimer`, `CombatExperience`, `ContentTracker`, `CustomBars`, `CustomPlayerList`, `GameBars`, `GameNotification`, `GuardianAngelsTracker`, `HeldItemCooldown`, `HeldItemName`, `InfoBoxFeature`, `LootrunOverlays`, `MageDistortion`, `MantleShieldTracker`, `Objectives`, `PartyMembers`, `PowderSpecialBar`, `RaidProgressFeature`, `Scoreboard`, `ServerUptimeInfo`, `ShamanMask`, `ShamanTotemTimer`, `SpellCastMessage`, `StatusEffects`, `StopwatchFeature` (NumPad0, NumPad virgule), `StreamerMode`, `TerritoryAttackTimer`, `TokenBars`, `TowerEffect` (sons et vignettes), `TowerStatsFeature`.

### `features.players`
`AutoJoinPartyFeature` (amis, même monde), `CustomNametagRendererFeature` (badges, équipement au survol), `HadesFeature` (partage PV, mana, position ; roue d'interaction au clic milieu), `PartyManagementScreenFeature` (O), `PlayerArmorHidingFeature`, `PlayerGhostTransparencyFeature`, `PlayerPingFeature`, `PlayerViewerFeature`.

### `features.redirects`
`ChatRedirectFeature` (une option `RedirectAction` par type de message : mana, potion, forgeron, guilde, etc. ; chat vers notifications), `InventoryRedirectFeature` (ramassage de pouches et potions), `TerritoryMessageRedirectFeature`.

### `features.tooltips`
| Feature | Rôle |
|---|---|
| `ItemStatInfoFeature` | Tooltip enrichi : % de roll, couleurs, tri des ID, poids ; Shift = plages, Ctrl = rerolls |
| `ItemCompareFeature` | Comparaison (NumPad Entrée maintenu, NumPad + pour sélectionner, 4 max), tags Equipped/Hovered/Selected |
| `ItemGuessFeature` | Objets possibles d'un non identifié, avec prix |
| `IngredientPouchTooltipCustomizationFeature` | Fusion et tri de la pouch |
| `TooltipFittingFeature`, `TooltipVanillaHideFeature` | Mise à l'échelle écran ; retrait des lignes vanilla |

### `features.trademarket`
`TradeMarketBulkSellFeature`, `TradeMarketDefaultSortOrderFeature`, `TradeMarketPriceConversionFeature`, `TradeMarketPriceMatchFeature`, `TradeMarketQuickSearchFeature` (§3.4).

### `features.ui`
| Feature | Rôle |
|---|---|
| `BulkBuyFeature` | Achat en série (§3.3) |
| `ContainerScrollFeature` | Molette = page suivante ou précédente |
| `CustomTradeMarketResultScreenFeature` | Écran de résultats (§3.4) |
| `CustomGuildLogScreenFeature`, `CustomSeaskipperScreenFeature`, `CustomTerritoryManagementScreenFeature` (U) | Écrans de remplacement ; `ShiftBehavior` permet de revenir au vanilla avec Shift |
| `CustomLoadingScreenFeature`, `WynncraftPauseScreenFeature`, `WynncraftButtonFeature` | Chargement, pause, bouton de connexion |
| `EmoteWheelFeature` | Roue d'émotes (8 boutons) |
| `WynntilsContentBookFeature` | Content Book (K), menu Wynntils (I), guides, gestion HUD |
| `ProfessionHighlightFeature`, `CraftingProfessionLevelProgressBarFeature` | Surbrillance par métier ; barre de niveau |
| `AutoExpandUseItems`, `LobbyUptimeFeature`, `MountJumpBarFeature` | Confort |

### `features.utilities`
`AutoApplyResourcePackFeature`, `AutoProgressDialogueFeature`, `AutoSkipCutscenesFeature`, `BuildLoadoutsFeature`, `CharacterSelectionUtilitiesFeature`, `EnhancedStreamerModeFeature`, `FixCrosshairPositionFeature`, `GammabrightFeature` (G), `HighlightGatheringNodesFeature`, `PerCharacterGuildContributionFeature`, `SilencerFeature`, `TranscribeMessagesFeature`, `ValuablesProtectionFeature` (alerte avant vente ou reroll d'objets de valeur), `XpGainMessageFeature`.

### `features.wynntils`
`BetaWarning`, `Changelog`, `CharacterInfoIndicator`, `Commands`, `DataCrowdSourcing`, `DownloadProgress`, `FixPacketBugs`, `Updates`, `WeeklyConfigBackup`, `WynntilsHintMessages`, `WynntilsTelemetry` (suffixe `Feature`).

## 2. Overlays

### 2.1 Modèle (`core.consumers.overlays`)

```
AbstractConfigurable
 └ Overlay
    ├ DynamicOverlay (a un id, instanciable)
    │   ├ TextOverlay   → InfoBoxOverlay, ...
    │   └ BarOverlay    → CustomBarOverlayBase → 5 barres custom
    └ ContainerOverlay<T> (empile des enfants)
```

**`Overlay`**
- Options persistées : `enabledTemplate`, `position`, `size`, `userEnabled`, `placementLocked`, `renderElement`, `renderOrder`, `horizontalAlignmentOverride`, `verticalAlignmentOverride`.
- Visibilité : un `enabledTemplate` non vide (fonction booléenne) **remplace** `isVisible()` ; en cas d'erreur, l'overlay affiche l'erreur. Sinon : `isVisible() && ((onWorld && !cutscene) || !hideWhenNoGui())`.
- Cycle : `tick()` calcule, `render()` dessine, `renderPreview()` sert à l'éditeur. Un overlay qui plante est désactivé et signalé.

**Positionnement (`OverlayPosition`)** : `(verticalOffset, horizontalOffset, VerticalAlignment, HorizontalAlignment, AnchorSection)`.
- L'écran est découpé en 3×3 `SectionCoordinates` (`TOP_LEFT` … `BOTTOM_RIGHT`), recalculées au redimensionnement.
- `x = LEFT: s.x1+off ; CENTER: (s.x1+s.x2-w)/2+off ; RIGHT: s.x2+off-w` (idem en y).
- `getBestPositionFor(...)` : la section est celle qui contient le centre ; l'alignement vient du tiers de section ; les offsets sont recalculés pour garder la position visuelle. Ce ré-ancrage rend la disposition stable à toute résolution.
- `OverlaySize` : minimum 3×3.

**`TextOverlay`** : `textShadow` (OUTLINE), `fontScale`, `fitText`, `backgroundColor` (transparent), `backgroundBorderWidth`. `tick()` évalue `getTemplate()` via `Managers.Function.doFormatLines` ; `getPreviewTemplate()` pour l'éditeur ; template vide = invisible.

**`InfoBoxOverlay`** : `TextOverlay` + `CustomNameProperty`. Trois champs : `content` (template), `colorTemplate` (évalué en `CustomColor`), `customName`. Aperçu par défaut : `&cX: {x(my_loc):0}, &9Y: {y(my_loc):0}, &aZ: {z(my_loc):0}`.

**`BarOverlay`** : paire `BarOverlayTemplatePair(textTemplate, valueTemplate)`, la valeur étant un `CappedValue` ; texte au-dessus, texture de barre à 10 px dessous. Options : `flip`, `animationTime` (2 ; lissage `p -= t*0.1*(p - cible)` par tick), `heightModifier`, `textShadow`. `CappedValue.EMPTY` ne met pas à jour et n'affiche rien en aperçu.

**Barres custom** (`overlays.custombars`) : Universal, Health, Mana, Experience, Bubble ; `@OverlayGroup(instances = 0)`, créées par l'utilisateur.

**`ContainerOverlay`** : `growDirection` (`UP, DOWN, LEFT, RIGHT, CENTER_VERTICAL, CENTER_HORIZONTAL`), `spacing` (3). Impose position, dimension transverse et alignement aux enfants.

**`OverlayManager`** : découvre par réflexion, gère l'ordre de rendu par `RenderElementType` (valeurs vues : `BOSS_BARS, SCOREBOARD, HOTBAR, ACTION_BAR, CROSSHAIR, PLAYER_TAB_LIST, CHAT, GUI_POST`), rend sur `RenderEvent.Pre`/`Post` et mesure le temps par classe.

### 2.2 Inventaire (`overlays`)

| Groupe | Classes |
|---|---|
| Barres de jeu (`gamebars`, base `BaseBarOverlay extends Overlay`, pas `BarOverlay`) | `HealthBar`, `ManaBar` (via `OverflowableBarOverlay`), `BloodPoolBar`, `ManaBankBar`, `CommanderBar`, `CorruptedBar`, `FocusBar`, `FocusedMobHealthBar`, `HolyPowerBar`, `MantraBar`, `MirrorImageBar`, `MomentumBar`, `NightcloakKnivesBar`, `OnTheBrinkBar`, `OphanimBar` (suffixe `Overlay`) |
| Info boxes | `infobox.InfoBoxOverlay` |
| Minimap (`minimap`) | `MinimapOverlay`, `CoordinatesOverlay`, `TerritoryOverlay` |
| Lootrun (`lootrun`) | `LootrunTaskName`, `LootrunBeaconCount`, `LootrunMissions`, `LootrunTrials` |
| Raids, contre-la-montre | `RaidProgressOverlay`, `TimeTrialOverlay` |
| Objectifs (`objectives`) | `ObjectiveOverlayBase`, `GuildObjectiveOverlay`, `DailyObjectiveOverlay` |
| Groupe, liste | `PartyMembersOverlay` (PV/mana via Hades), `CustomPlayerListOverlay` |
| Guilde, guerre | `TerritoryAttackTimer`, `TowerStats`, `TowerAuraTimer`, `TowerVolleyTimer` |
| Bombes, événements | `BombBellOverlay`, `AnnihilationSunOverlay`, `ServerUptimeInfoOverlay` |
| Classe | `ShamanMask`, `ShamanTotemTimer`, `MageDistortion`, `ArcherBeastTracker`, `ArrowShieldTracker`, `GuardianAngelsTracker`, `MantleShieldTracker`, `AbilityCooldowns`, `PowderSpecialBar` |
| Totems | `MobTotemTimerOverlay`, `GatheringTotemTimerOverlay` |
| Texte, HUD | `CombatExperience`, `ContentTracker`, `GameNotification`, `HeldItemName`, `HeldItemCooldown`, `MountTraits`, `Scoreboard`, `SpellCastMessage`, `SpellInputs`, `StatusEffects`, `StreamerMode`, `TokenBars`, `stopwatch.StopwatchOverlay` |

Options notables :
- **Minimap** : `zoomLevel`, `poiScale` 0.6, `followPlayerRotation`, `maskType` (rectangle ou cercle), `borderType`, `pointerType`, `showCompass`, `hideWhenUnmapped`, joueurs distants (ami, groupe, guilde, chacun avec « always render »).
- **Coordinates** : `compassStyle`, `compassEnd`, `compassDirectionYPos`, option d'affichage d'origine.
- **Territory** : `showOwner`.

### 2.3 Éditeur HUD (`screens.overlays`)

**`selection.OverlaySettingsScreen`** (liste) : filtres All / Built-in / Custom, recherche, « Add Info Box », « Add Custom Bar » (`CustomBarSelectionScreen`), suppression, édition des options, aperçu, Free Move, Save/Close. 8 overlays et 4 options par page.

**`placement.OverlayManagementScreen`** (déplacement libre) :

| Entrée | Effet |
|---|---|
| Glisser le corps | Déplacer |
| Glisser un bord ou un coin | Redimensionner |
| Clic gauche | Panneau `OverlayPositionPanel` (X, Y, largeur, hauteur, alignement du contenu, verrou) |
| Clic droit | Réglages de l'overlay |
| Clic milieu / Shift+milieu | Verrouiller / réinitialiser |
| Flèches / Shift+flèches | Déplacer de 1 / changer l'alignement du contenu |
| Ctrl+Z ; Ctrl+Y ou Ctrl+Shift+Z | Annuler ; rétablir (`OverlayEditHistory`, 100 entrées) |
| Shift / Ctrl pendant le glisser | Sans magnétisme / guides d'écran seuls |
| Entrée / Échap | Valider / quitter |

Boutons : Help (`OverlayHelpPanel`, défilant), aperçu, afficher les autres, annuler/rétablir, ordre de rendu, déplacer la barre de boutons haut/bas, Apply, Close (abandonne).

**Magnétisme (`OverlaySnapAxis`, un par axe)** : capture à **1 px**, libération à **6 px** (hystérésis). Points testés : deux bords et centre. Cibles : guides d'écran et bords/centres des autres overlays ; à égalité, le guide d'écran gagne.

**`ordering.OverlayOrderingScreen`** : ordre de superposition (haut de liste = au-dessus), 9 lignes par page ; les entrées sans boutons représentent les éléments vanilla.

**Templates** : les textes passent par le moteur de fonctions (`{fonction(args)}`, codes couleur `&`), édités dans les options de l'overlay.

## 3. Conteneurs, inventaire, marché

### 3.1 `ContainerSearchFeature`

**Portée** (chacune avec sa case `filterInX`) : banques de compte et de personnage, block bank, bibliothèque, misc bucket, banque de guilde, membres, badges et territoires de guilde, cosmétiques, content book, housing (liste, jukebox, sélection de chanson), jukebox. Profils : DEFAULT, NEW_PLAYER, LITE.

**Placement** (`addWidgets`, `ScreenInitEvent.Pre`, `ChestMenu` uniquement) :
```
renderX = (screen.width  - imageWidth)  / 2
renderY = (screen.height - imageHeight) / 2 - container.renderYOffset()
champ : (renderX + imageWidth - 175, renderY - 20), hauteur 20
        largeur 175 (simple), ou 155 (avancé) + bouton ✎ 20×20 en (renderX+157, renderY-20)
```
Le champ est donc **au-dessus du GUI, aligné à droite**. Le texte est conservé d'une page à l'autre.

**Widget** : clic gauche = focus et curseur ; **clic droit = vider**. Fond noir, bordure grise, texte indicatif.

**Filtrage** : sur les seuls slots de `container.getBounds()` et les seuls `WynnItem`. Simple : sous-chaîne insensible à la casse sur le nom. Avancé : `Services.ItemFilter.matches`. Le résultat est stocké sur l'objet (`WynnItemData.SEARCHED_KEY`) et dessiné en arc **magenta** autour du slot (`SlotRenderEvent.Post`). Les objets non correspondants ne sont ni masqués ni grisés.

**Auto-pagination (touche Entrée, champ non vide, hors édition de banque)** :
1. Sens avant par défaut ; arrière si le bouton « suivant » n'existe plus ; le survol du bouton précédent ou suivant impose le sens.
2. Shift+Entrée dans un stockage personnel : clic sur `Models.Bank.QUICK_JUMP_SLOT` (retour page 1) puis recherche.
3. Clic sur la flèche, attente d'un nouveau `stateId`, puis réévaluation.
4. Arrêt : correspondance trouvée, plus de page, clic manuel ou fermeture.
5. Banque de guilde : au moins 500 ms entre deux pages.

### 3.2 Banque (`PersonalStorageUtilitiesFeature`, `screens.container.widgets`)
`PersonalStorageUtilitiesWidget` : boutons `QuickJumpButton` par page (clics gauche et droit ; page courante en vert, pages indisponibles en gris), `PersonalStorageEditModeButton` et champ de renommage (validé par Entrée). `jumpToDestination` passe par les destinations natives (`getQuickJumpDestinations()`, la plus proche) puis avance page par page.

### 3.3 Autres comportements d'inventaire

**`ItemHighlightFeature`** : fond coloré derrière l'icône (`SlotRenderEvent.Pre` et hotbar), texture `WYNN` par défaut, opacités séparées, option pour l'objet tenu. Couleur mise en cache sur l'objet (`HIGHLIGHT_KEY`).

| Rareté | RGB | Ingrédient/matériau | RGB |
|---|---|---|---|
| Normal | 255,255,255 | 0★ (ingrédient) | 102,102,102 |
| Unique | 255,255,0 | 1★ | 255,247,153 |
| Rare | 255,0,255 | 2★ | 255,255,0 |
| Legendary | 0,255,255 | 3★ | 230,77,0 |
| Fabled | 255,85,85 | | |
| Mythic | 76,0,76 | Crafted : 0,138,138 | |

Également : objets de boutique, powders, emerald pouches.

**`ItemLockFeature`** : touche **H** sur le slot survolé. Persisté **par personnage** (`Map<characterId, Set<slot>>`), icône 8×8 à `(+12, -4)`. Par défaut seul le **jet** (clic THROW et `DropHeldItemEvent`) est bloqué ; `blockAllActionsOnLockedItems` bloque les autres clics, avec exceptions (échange d'équipement, items « interact », clic droit sur pouch ou potion multiple). Bloque aussi les clics en cinématique et le slot offhand.

**`ItemFavoriteFeature`** : bascule par touche (non liée). Un coffre de récompense contenant un favori refuse de se fermer ; `lootChestCloseOverride` = 3 tentatives (0 = jamais).

**`InventoryEmeraldCountFeature`** : total affiché **sur le côté du GUI** (gauche par défaut), en textures 28 px ou texte. Haut = conteneur, bas = inventaire ; fusion possible ; `smartEmeraldPouchRendering` soustrait le contenu de la pouch ouverte. Évite de chevaucher les widgets de banque et de Bulk Buy.

**`BulkBuyFeature`** : boutiques dont le slot 4 finit par « Merchant » (émeraudes, ou Treasure Merchant en objets). **Shift+clic** met en file `bulkBuyAmount` (4) ; le tooltip affiche le prix multiplié. Vérifie les moyens, refuse de mélanger deux objets, puis émet un clic droit toutes les `bulkBuySpeed` ticks. `BulkBuyWidget` à gauche du GUI montre objet, quantité restante et total ; fermer annule.

### 3.4 Trade Market

**Quick Search** (clic milieu sur un résultat) : nettoie le nom (préfixes, glyphes, potions, clés), clique le slot 47, intercepte la saisie chat et répond avec le nom (`instantSearch` ; Shift inverse, le chat s'ouvre prérempli). Sur une gear box : liste cliquable des objets possibles. `autoCancel` envoie `cancel` sur Échap.

**Écran de résultats** (`screens.trademarket.TradeMarketSearchResultScreen` + `TradeMarketSearchResultHolder`, qui enveloppe le conteneur réel) :
- Charge par lots de **10 pages**, 42 objets par page (slots 26/35 précédent/suivant, 8 retour, 53 tri) ; affiche « N pages loaded » ou « All pages loaded ».
- Filtre et tri côté client avec `ItemSearchWidget` (tri activé) et bouton ✎.
- `PresetButton` : **clic gauche = enregistrer** la requête, **clic droit = charger**.
- Cliquer un objet rejoue la navigation jusqu'à sa page puis clique le slot réel.

**Vente** : `TradeMarketBulkSellFeature` (jusqu'à 3 quantités configurables, défaut 64, plus « tout ») ; `PriceMatch` (aligner sur l'offre la plus basse ou la demande la plus haute, `undercutBy`) ; `PriceConversion` (calculs et abréviations d'émeraudes, taxe incluse) ; `DefaultSortOrder`.

### 3.5 Langage de filtre (`services.itemfilter.ItemFilterService`)

Jetons séparés par des espaces :
- texte libre : sous-chaîne du nom ;
- `clé:valeur[,valeur]` : clé ou alias d'un `ItemStatProvider`, limité aux `ItemProviderType` du contexte ;
- `sort:a,^b` : décroissant par défaut, `^` = croissant ; les objets sans la statistique sont exclus.

| Filtre | Formes |
|---|---|
| Entier, capped, stat | `n`, `a-b`, `>n`, `>=n`, `<n`, `<=n` |
| Pourcentage de roll | `n%`, `a-b%`, `>n%`, `<n%` |
| Chaîne | texte, ou `"exact"` |
| Booléen / « any » | filtres dédiés (`BooleanStatFilter`, `AnyStatFilters`) |

Familles de providers : prix (unitaire, total, quantité), niveau, rareté, type, classe, major ID, powder slots, DPS, PV, métiers, tier, qualité, durabilité, charges, skills et prérequis, toutes les stats (`ActualStatProvider`), favori, montures, territoires.

**Aide à la saisie** (ce n'est **pas** une liste d'autocomplétion) :
- coloration syntaxique en direct (clé jaune, valeur or, `sort` violet, erreur rouge) ;
- erreurs en tooltip ;
- icône ⓘ (`ItemSearchHelperWidget`) : documentation paginée des filtres et clés, 4 par page (clic gauche/droit).

Aucune complétion au clavier (Tab) n'a été repérée dans ces widgets.

**`screens.itemfilter.ItemFilterScreen`** (bouton ✎) : constructeur graphique. Liste de providers avec recherche (filtres All / Used / Unused), éditeurs par type (`screens.itemfilter.widgets`, numériques, texte, booléen), tris réordonnables, champ nom d'objet, aperçu de la requête, Apply / Return. **Presets** (`Storage<List<Pair<nom, requête>>> presets`) : sauver sous un nom, sélectionner, supprimer, monter, descendre, défiler.

## 3 bis. Cartes (`screens.maps`)

**`AbstractMapScreen`** : pan, zoom (molette, `+`/`-`, boutons par pas de 5, Shift pas de 1), bornes du monde X ∈ [-2400, 1650], Z ∈ [-6600, -150], centre par défaut (-360, -3000).

**`MainMapScreen`** :

| Entrée | Effet |
|---|---|
| Ctrl maintenu | Afficher les territoires |
| Clic gauche POI | Remplacer le marqueur boussole (Shift : ajouter) |
| Clic gauche marqueur | Le retirer |
| Clic droit | Centrer sur le joueur (Shift : cycler entre marqueurs) |
| Clic milieu | Marqueur à la position |
| Shift+milieu | Créer ou éditer un waypoint |
| Alt+milieu | Supprimer un waypoint |

Boutons : nouveau waypoint, gestion, partage de position (gauche = guilde, droit = groupe, Shift = position du marqueur), centrer, filtre de récolte, carte de guilde, aide.

- **`PoiCreationScreen`** : nom, couleur, X/Y/Z, icône, visibilité (`CustomPoi.Visibility` : DEFAULT selon le zoom, ALWAYS, HIDDEN), aperçu carte.
- **`WaypointManagementScreen`** : liste, sélection multiple, tri (icône, nom, etc.), **import/export via presse-papiers** (sélection ou tout).
- **`GuildMapScreen`** : territoires ; **Shift+clic droit** exécute `gu territory <nom>`.
- **`GatheringNodeFilterScreen`** : nœuds affichés sur carte et minimap.
- **`CustomSeaskipperScreen`** : destinations cliquables sur carte.

**Marqueurs et balises** : `Models.Marker.USER_WAYPOINTS_PROVIDER` gère plusieurs marqueurs (position fixe ou `DynamicLocationSupplier` qui suit une cible) ; `BeaconBeamFeature` et `WorldWaypointDistanceFeature` les rendent dans le monde. POI et données : `services.map.pois`, `services.poi`.

**`screens.territorymanagement`** : remplacement du menu de territoires de guilde (`TerritoryManagementScreen` + `Holder`), widgets par territoire, filtres et tris rapides, surbrillances, production globale, loadouts.

## 3 ter. Autres écrans

### 3.6 Onglets de chat (`screens.chattabs`, `services.chat.ChatTabService`)
- `ChatTab(name, consuming, autoCommand, Set<RecipientType> filteredTypes, customRegexString)`.
- Défauts : All, Global, Local, Guild (`/g`), Party (`/p`), Private (`/r`), Shout.
- `RecipientType` : INFO, CLIENTSIDE, GLOBAL, LOCAL, GUILD, PARTY, PRIVATE, SHOUT, PETS.
- Chaque onglet a son `ChatComponent` et un indicateur de non-lus ; changer d'onglet remplace les messages du chat vanilla. L'envoi passe par le service (préfixe `autoCommand`).
- `ChatTabsScreen` remplace l'écran de chat ; `ChatTabEditingScreen` : nom, commande auto, types, regex, consommation, ordre.

### 3.7 Guides (`screens.guides`)
`WynntilsGuideScreen` (colonne de types défilante) avec un `GuideContainerWidget` par type : gear, sets, ingredient, material, powder, emerald (+ pouches, unités), tome, charm, aspect, augment, rune, ward, dungeonkey, gatheringtool. Recherche avec le même langage de filtre, filtres rapides, bascule filtres/tris, **favoris** avec export/import presse-papiers, `GuideItemStack` pour les icônes et tooltips.

### 3.8 Menu Wynntils (`screens.wynntilsmenu.WynntilsMenuScreen`, touche I)
Grille d'icônes avec tooltip : Quest/Content Book, carte, Lootrun Paths, waypoints, Guides, Statistiques, Item Record, Réglages, Overlay Management, Crowd Sourcing, Downloads.

### 3.9 Réglages (`screens.settings`)
`BaseWynntilsBookSettingsScreen` (style livre) → `WynntilsFeaturesSettingsScreen`, `WynntilsCoreSettingsScreen`.
- Gauche : 16 features par page, catégories, activation/désactivation ; droite : 4 options par page.
- Recherche globale (features et options), cycle du filtre d'état activé.
- **Apply** (`saveConfig`), Close (abandon), **Import/Export** (tout ou sélection), `ConfigProfileScreen`.
- Widgets : booléen, enum, texte, couleur (`screens.colorpicker`), reset, overlays.

### 3.10 Chemins de lootrun
- `screens.lootrunpaths.WynntilsLootrunPathsScreen` : liste paginée, rechargement. Clic gauche = charger/décharger, milieu = ouvrir le dossier, droit = voir sur la carte, **Shift+droit = supprimer** (fichier `<nom>.json`).
- `services.lootrunpaths` : parser, compiler, renderer, instance.
- `commands.LootrunCommand` : `load, record, save, note (add/list/delete), clear, delete, rename, chest (add/remove), undo, folder, screen`.

### 3.11 Build Loadouts (`screens.buildloadouts`)
- Entrée : `BuildLoadoutsFeature` ajoute un bouton centré au-dessus du menu Character Info.
- Catégories : **Build** complet, **Ability Tree**, **Skill Points** (et objets), **Aspects** ; tomes affichés dans le détail.
- Création avec nom ; liste avec recherche et favoris.
- Détail : **Load** et **Update** (clic gauche = exécuter, clic droit = changer de catégorie), renommer, supprimer ; `StatusWidget` pour la progression.

### 3.12 Divers
- `screens.activities` : Content Book personnalisé (recherche, récompenses, suivi).
- `screens.itemsharing` : `ItemSharingScreen` (groupe, guilde, presse-papiers, encodage étendu) et `SavedItemsScreen` (Item Record avec catégories).
- `screens.partymanagement`, `playerviewer`, `emotewheel`, `statistics`, `downloads`, `update`, `changelog`, `loading`, `secrets`, `crowdsourcing`, `compatibility`, `transcription`, `colorpicker`.

## 4. Points à retenir pour un portage
1. Persister ancre + alignement + offset, jamais des pixels absolus.
2. Séparer `tick()` (évaluation des templates) de `render()`.
3. Calculer surbrillance et recherche une fois, les stocker sur l'objet, les lire au rendu.
4. Unifier la requête de filtre : conteneurs, marché, guides et presets partagent un seul parseur.
5. Auto-pagination : attendre la confirmation serveur (`stateId`), limiter le débit, annuler sur toute action manuelle.
6. Bulk Buy et recherche automatique envoient des clics au serveur : à évaluer au regard des règles Wynncraft avant tout portage.
