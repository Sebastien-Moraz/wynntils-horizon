# Référence Wynntils (Java) — Partie 2 : Models & Services

Source : `wynntils-java-ref/common/src/main/java/com/wynntils/` (LGPLv3). Paquets abrégés : `models.*` = `com.wynntils.models.*`, `services.*` = `com.wynntils.services.*`.

**Niveau de vérification.** Sections 3 (itemfilter), 4 (pondérations), le calcul des rolls, la banque et les URL : code lu directement. Les rôles des petits models/services sont déduits des noms de classes et de leurs méthodes publiques ; relire la classe avant de la porter. La section 9 liste ce qui n'a pas été lu.

## 0. Architecture

- `Models.X` : état du jeu déduit du serveur (chat, scoreboard, action bar, bossbars, labels d'entités, conteneurs).
- `Services.X` : fonctions transverses (filtres, carte, réseau, statistiques) sans équivalent direct dans le protocole Wynncraft.
- Les accès statiques passent par `com.wynntils.core.components.{Models,Services,Handlers,Managers}`.
- Les registres déclarent leurs JSON via `registerDownloads(DownloadRegistry)`, avec des `Dependency` entre téléchargements.

## 1. Models — Items & Gear

### 1.1 Pipeline d'annotation

`ItemStack` → `handlers.item` essaie les `ItemAnnotator` enregistrés par `models.items.ItemModel` → l'`ItemAnnotation` (un `WynnItem`) est attachée au stack.

Ordre d'enregistrement (le premier qui matche gagne, à conserver au portage) :

- **Jeu** : Gear, GearBox, Tome, Charm, Ingredient, Material, OuterVoidItem, UnknownGear, AbilityShard, Amplifier, Aspect, CorruptedCache, CraftedConsumable, CraftedGear, CrafterBag, DungeonKey, Emerald, EmeraldPouch, GatheringTool, Insulator, Mount, MultiHealthPotion, Potion, Powder, Rune, Simulator, TeleportScroll, Trinket, Ward.
- **GUI** : AbilityTree, AbilityTreeNode, AbilityTreeReset, Activity, ArchetypeAbilities, Character, DailyRewardMultiplier, Gambit, GuildLog, IngredientPouch, LeaderboardSeason, RaidPlayer, SeaskipperDestination, Server, SkillCrystal, SkillPoint, StoreTier, Territory, TerritoryUpgrade, TradeMarketIdentificationFilter.
- Puis `MiscAnnotator` et `ItemModel.FallbackAnnotator` (`new WynnItem()`).

API : `getWynnItem(stack)`, `asWynnItem(stack, Classe)` (classe **exacte**), `asWynnItemProperty(stack, Interface)` (`isAssignableFrom`).

`WynnItem` porte un `WynnItemData`, cache clé/valeur (`itemstack`, `highlight`, `overlay`, `tooltip`, `searched`, `favorite`, `price`) vidé à chaque `onUpdate(ItemStack)`.

### 1.2 Hiérarchie

`WynnItem implements ItemAnnotation` → `items.items.game.GameItem` ou `items.items.gui.GuiItem`.

| Classe (`items.items.game`) | Propriétés (`items.properties.*ItemProperty`) | État principal |
|---|---|---|
| `GearItem` | GearTier, GearType, Leveled, Powdered, Rerollable, Shiny, Identifiable<GearInfo,GearInstance>, Classable, Set, Requirement, Paged | `gearInfo`, `gearInstance` (null = guide/non identifié), `gearInstanceRequirements`, `shinyStat` |
| `UnknownGearItem` | comme GearItem, `Identifiable<UnknownGearItem,…>` | gear absent de la base : tout est parsé du tooltip |
| `CraftedGearItem` | GearTier, GearType, Durable, Leveled, Powdered, Crafted, Classable, Requirement, Paged | dps, health, durability, damages, defences, identifications, powders, creator |
| `CraftedConsumableItem` | Uses, GearTier, Leveled, Crafted, Duration | type, identifications, effects, namedEffects |
| `TomeItem` | GearTier, GearType, Rerollable, Leveled, Requirement, Identifiable<TomeInfo,TomeInstance> | |
| `CharmItem` | idem TomeItem + Paged | `CharmInfo`, `CharmInstance` |
| `IngredientItem` | QualityTier, Leveled, Named, Profession | `IngredientInfo` |
| `MaterialItem` | QualityTier, Leveled, Profession, Named | `MaterialInfo`, `tier` |
| `PowderItem` | Named, NumberedTier | `PowderTierInfo` |
| `EmeraldPouchItem` | Named, NumberedTier, EmeraldValued | `tier`, `value`, `capacity` |
| `EmeraldItem` | EmeraldValued, Named | `EmeraldUnits`, montant paresseux |
| `GearBoxItem` | GearTier, Leveled | `gearType`, `gearTier`, `levelRange` |
| `GatheringToolItem` | NumberedTier, Durable, GearTier, Leveled, Profession, Named | `GatheringToolInfo`, durabilité |
| `AspectItem` | Named, GearTier, Classable, NumberedTier | `AspectInfo`, `aspectTier` |
| `PotionItem` | Uses, Leveled | `PotionType`, effets |
| `MultiHealthPotionItem` | Uses | |
| `AmplifierItem` | NumberedTier, GearTier, Named | |
| `MountItem` | GearTier, Named | `MountType`, `MountInfo` |
| `DungeonKeyItem` | Named, Targeted | `Dungeon`, broken, corrupted |
| `TrinketItem` | GearTier, Uses | |
| `InsulatorItem`, `SimulatorItem` | GearTier, Named | |
| `CrafterBagItem`, `CorruptedCacheItem`, `OuterVoidItem` | GearTier | |
| `RuneItem`, `WardItem` | Named | |
| `TeleportScrollItem` | Targeted | |
| `AbilityShardItem`, `MiscItem` | — | |

`items.items.gui` : `AbilityTreeItem`, `AbilityTreeNodeItem`, `AbilityTreeResetItem`, `ActivityItem`, `ArchetypeAbilitiesItem`, `CharacterItem`, `DailyRewardItem`, `GambitItem`, `GuildLogItem`, `IngredientPouchItem`, `LeaderboardSeasonItem`, `RaidPlayerItem`, `SeaskipperDestinationItem`, `ServerItem`, `SkillCrystalItem`, `SkillPointItem`, `StoreItem`, `TerritoryItem`, `TerritoryUpgradeItem`, `TradeMarketIdentificationFilterItem`.

### 1.3 GearInfo (statique) et GearInstance (exemplaire)

**`models.gear.type.GearInfo`** (record, issu de `gear.json`) : `name, type (GearType), tier (GearTier), emblem, powderSlots, metaInfo, requirements, fixedStats, elements, variableStats: List<Pair<StatType,StatPossibleValues>>, setInfo: Optional<SetInfo>`.

- `GearMetaInfo` : `restrictions, material, obtainInfo, lore, apiName, allowCraftsman, preIdentified`.
- `GearRequirements` : `level, classType?, skills: List<(Skill,int)>, quest?, questLevel`.
- `models.stats.type.FixedStats` : `averageDps, healthBuff, attackSpeed?, majorIds?` (un seul), `damages, defences`.
- `GearInfoRegistry` : lookup par nom affiché et par `apiName` ; dépend de `model_data.json`, `sets.json`, `item_obtain_v2.json`.

**`GearTier`** (`couleur`, `baseCost`, `costMultiplier`) : NORMAL (blanc, 0, 0), UNIQUE (jaune, 3, 0.5), RARE (rose, 8, 1.2), SET (déprécié), LEGENDARY (aqua, 12, 4.5), FABLED (rouge, 16, 8.0), MYTHIC (violet, 90, 18.0), CRAFTED (dark aqua, 0, 0). Coût d'identification = `baseCost + ceil(level × costMultiplier)`.

**`GearInstance`** : `identifications: List<StatActualValue>`, `powders: List<(Powder,int)>`, `powderSpecial`, `rerolls`, `overallQuality: Optional<Float>`, `setInstance`.
`isPerfect` = qualité ≥ 100 ; `isDefective` = qualité présente et ≤ 0.

Autres : `GearInstanceRequirements`, `GearAttackSpeed`, `GearRestrictions`, `GearMajorId`, `SetInfo(name, cleanName, bonuses: Map<nbPièces,SetBonus>, items)`, `SetBonus(major, minor)`, `SetInstance(equippedCount, totalCount, bonuses, name, majorIdLines)` (`models.gear.SetModel`).

`GearModel.getPossibleGears(GearBoxItem)` : même type, même tier, `canBeGearBox`, niveau requis dans la plage ; résultat mis en cache.

### 1.4 Stats, rolls, étoiles (`models.stats`)

Classes : `StatModel`, `StatCalculator`, `StatListOrderer`, `ShinyModel` ; types `StatType` (`SkillStatType, MiscStatType, DamageStatType, SpellStatType, DefenceStatType`), `StatUnit`, `StatListOrdering` ; builders dans `stats.builders`.

- `StatPossibleValues(statType, range, baseValue, isPreIdentified)`
- `StatActualValue(statType, value, internalRoll: RangedValue, perfectInternalRoll, vanillaMeter)`

**Plage de roll interne** (`StatType.getStatCalculationInfo`) :

| baseValue | roll interne | arrondi normal / `calculateAsInverted` | borne |
|---|---|---|---|
| > 0 | 30..130 % | HALF_UP / HALF_DOWN | min 1 |
| ≤ 0 | 70..130 % | HALF_DOWN / HALF_UP | max −1 |

- Valeur = `round(base × roll / 100)` ; un résultat 0 devient `signum(base)`.
- Si `preIdentified`, la plage est `[base, base]`.
- Roll inverse : bornes brutes `(value×100 − 50)/base` et `(value×100 + 49)/base` (échangées si base < 0 ; `base` et `value` négativés si `calculateAsInverted`), puis `ceil`/`floor` et clamp. Sans roll parfait, le roll maximal est exclu si possible.
- **Pourcentage** = `inverseLerp(range.min, range.max, value) × 100`, inversé (`100 − x`) si `treatAsInverted`. Si la valeur sort de la plage (ou pas de `possibleValues`) et qu'un `vanillaMeter` existe, on utilise le meter, marqué `estimated`.
- **Qualité globale** = moyenne simple des pourcentages des stats non fixes (les hors plage ne comptent que si elles ont un meter).
- **Chances** : `getPerfectChance`, `getIncreaseChance`, `getDecreaseChance` (affichage des chances de reroll).
- Trois drapeaux distincts : `displayAsInverted`, `treatAsInverted`, `calculateAsInverted`.

**Étoiles** : une recherche dans `handlers/tooltip`, `models/{stats,gear,wynnitem}` n'a trouvé aucun calcul d'étoiles. `StatActualValue` porte `internalRoll`, `perfectInternalRoll` et `vanillaMeter` ; ne pas supposer de règle d'étoiles côté Wynntils sans la vérifier (§9).

**Shiny** : `ShinyModel` + `shiny_stats.json` ; `ShinyStat(statType: ShinyStatType, value, shinyRerolls)`.

`StatModel` charge `id_keys.json` (ID numérique ↔ StatType, utilisé par l'encodage) et expose `fromDisplayName`, `fromInternalRollId`, `fromApiName`, `buildActualValue`. Les `apiName` suivent l'API Wynncraft : `rawHealth`, `healthRegen`, `healthRegenRaw`, `manaRegen`, `rawMaxMana`, `sprintRegen`, `rawStrength`, dégâts `raw<Élément><Attaque>Damage`.

### 1.5 Encodage d'items (partage chat)

`items.ItemEncodingModel` : `encodeItem / decodeItem / canEncodeItem / makeItemString` ; la chaîne est faite de caractères de zones Unicode spéciales, suivie d'un `"nom"` optionnel.

- `ItemType` : GEAR 0, TOME 1, CHARM 2, CRAFTED_GEAR 3, CRAFTED_CONSUMABLE 4, MOUNT 5.
- `ItemTransformingVersion` 1..4 (v2 rerolls shiny, v3 roll parfait et tooltips Fruma, v4 meters numériques et powder specials).
- `ItemTransformerRegistry` (item ↔ blocs, `encoding.impl.item`) et `DataTransformerRegistry` (bloc ↔ octets, `encoding.impl.block` : Start, Type, Name, Identification, CustomIdentification, Powder, Reroll, Shiny, Damage, Defense, Requirements, Durability, Uses, Effects, CustomGearType, CustomConsumableType, Mount*, End).

### 1.6 Autres models « items »

| Paquet | Contenu |
|---|---|
| `wynnitem` | `WynnItemModel` (item_obtain_v2, material_conversions), `AbstractItemInfoDeserializer`, `parsing.WynnItemParser` (tooltip → header/lore/stats/misc, crafted), types `ItemObtainInfo`, `ItemMaterial`, `ItemEmblem`, `DropRestriction`, `ItemEffect`, `NamedItemEffect` |
| `rewards` | `RewardsModel`, `TomeInfoRegistry`, `CharmInfoRegistry` ; `TomeInfo(name,type,tier,emblem,metaInfo,requirements,variableStats)`, `CharmInfo` (sans type), `TomeType`, `RuneType`, `WardType`, `AmplifierInfo` |
| `ingredients` | `IngredientModel`, `IngredientInfoRegistry` ; `IngredientInfo(name, tier, level, apiName, material, professions, skillRequirements, positionModifiers, obtainInfo, duration, charges, durabilityModifier, variableStats)`, `IngredientPosition` |
| `profession` | `ProfessionModel` (XP, récolte, labels de nœuds et stations), `MaterialInfoRegistry`, `GatheringToolInfoRegistry` ; `MaterialInfo(name, level, apiName, chances, material, professionType, lore, emblem)` |
| `elements` | `ElementModel` (tiers de powders et specials) ; `Element` EARTH, THUNDER, WATER, FIRE, AIR (encodingId 0..4) ; `Skill`, `Powder`, `PotionType` |
| `emeralds` | `EmeraldModel` (comptage, formatage, pouches), `EmeraldUnits` |
| `spells` | `SpellModel` (séquences L/R lues dans l'action bar), `SpellCasterModel` (file de clics, `isBusy`), `QueuedMeleeScheduler`, `SpellCasterLagCorrectionTracker` |
| `aspects` | `AspectModel`, `AspectInfoRegistry` (aspects.json), `AspectContainerQueries` |
| `inventory` | `InventoryModel` (+ `InventoryWatcher`, équipement), `IngredientPouchModel` |
| `store` | `StoreModel` : modèles et glints cosmétiques |
| `resourcepack` | `ResourcePackModel`, `ModelGroupRegistry` (hashes de textures/modèles) |
| `trademarket`, `containers` | §1.7, §1.8 |

### 1.7 Conteneurs (`models.containers`)

`ContainerModel` enregistre des `Container` et expose `getCurrentContainer()`. Un `Container` se reconnaît par une **regex sur le titre** (glyphes de resource pack) ou un prédicat. Interfaces : `ScrollableContainerProperty` (slots/patterns page suivante/précédente), `SearchableContainerProperty extends Scrollable, Bounded` (`supportedProviderTypes()` ; liste vide = recherche texte simple), `BoundedContainerProperty`, `FullscreenContainerProperty`, `HighlightableProfessionProperty`.

**Stockage personnel** (`containers.containers.personal`, base `PersonalStorageContainer`, type `PersonalStorageType`) :

| Classe | Suffixe de titre | Type | finalPage | Recherche avancée |
|---|---|---|---|---|
| `AccountBankContainer` | `\uF000` | ACCOUNT_BANK | 21 | oui |
| `CharacterBankContainer` | `\uF001` | CHARACTER_BANK | 12 | oui |
| `PersonalBlockBankContainer` | `\uF002` | BLOCK_BANK | 12 | non |
| `IslandBlockBankContainer` | `\uF003` | BLOCK_BANK | 12 | non |
| `MiscBucketContainer` | `\uF004` | MISC_BUCKET | 12 | oui |
| `BookshelfContainer` | `\uF005` | BOOKSHELF | 12 | oui |

Préfixe commun du titre : `\uDAFF\uDFF0\uE00F\uDAFF\uDF68`. Slot précédent 51, suivant 52, bornes `(0,0,4,8)`, quick jump slot 7.

`BankModel` : page courante déduite du nom des boutons (`§f§lPage (\d+)…`) sur `ContainerSetContent` puis `ContainerSetSlot` (inventaire plein) ; persiste la dernière page par type (et par personnage) et `BankPageCustomization` (nom, `QuickJumpButtonIcon`).

**ContentBook** : `ContentBookContainer` + `activities.ContentBookQueries` (requêtes scriptées `QueryStep` : ouvrir l'item en hotbar, filtre slot 66, progression slot 68, page suivante slot 69). `ActivityModel` parse les entrées en `ActivityInfo`.

**LootChest** : `LootChestContainer extends RewardContainer`, `LootChestTier` TIER_1..4 (titre `Loot Chest [✫…]`), `LootChestModel` (27 slots ; persiste coffres ouverts, compteurs « dry » items/boxes/émeraudes/pouches 7–10, `MythicFind` ; émet `ValuableFoundEvent`).

**Autres conteneurs** : Inventory, CharacterInfo, CharacterSelection, CharacterCreation, AbilityTree, AbilityTreeReset, Aspects, MasteryTomes, CraftingStation, BlacksmithRepair/Sell, ScrapMenu, ItemIdentifier(+Augments), EmeraldPouch, IngredientPouch, MountFeeder, PlayerTrade, Cosmetic, Store, StorePage, Jukebox, Housing{List,Jukebox,SongSelect}, Guild{Bank,Management,MemberList,Territories,Diplomacy,Badges,Log}, LeaderboardRewards, RatingRewards, Seaskipper, Lobby, PartyFinderMatchFound, RaidStart, RaidRewardChest/Preview, LootrunRewardChest, `reward.{Daily,Objective,Challenge,Event,FlyingChest,ItemBomb,IngredientBomb}…Container`, `trademarket.TradeMarket{,Filters,Buy,Sell,Order,Trades,RevealItems}Container`.

### 1.8 Trade Market (`models.trademarket`)

`TradeMarketState` : NOT_ACTIVE, DEFAULT_RESULTS, FILTERS_PAGE, FILTERED_RESULTS, SELLING, BUYING, VIEWING_TRADES, VIEWING_ORDER, SEARCH/AMOUNT/PRICE_CHAT_INPUT, REVEAL_ITEMS.
`TradeMarketPriceInfo(price, silverbullPrice, amount)` avec `totalPrice = silverbullPrice × amount`, parsé du lore.
`TradeMarketPriceCheckInfo(recommendedPrice, bid, ask)`. `TradeMarketSortOrder` : MOST/LEAST_RECENT, MOST/LEAST_EXPENSIVE, HIGHEST/LOWEST_LEVEL_RANGE (slot 52). Presets de filtres persistés.

## 2. Models — Personnage, combat, monde

| Paquet | Classes principales → rôle |
|---|---|
| `account` | `AccountModel` : rang, Silverbull, rang supporter |
| `character` | `CharacterModel` (classe, ID, gamemodes, reskin), `CharacterSelectionModel`, `CharacterPhysicalModel` (déplacement, mort), `SkillPointModel` (lecture, sauvegarde, loadouts) ; `ClassType` MAGE, ARCHER, WARRIOR, ASSASSIN, SHAMAN, NONE (avec noms reskin) |
| `characterstats` | `CharacterStatsModel` (santé, mana, niveau, sprint, via `actionbar.matchers` à base de polices/glyphes), `CombatXpModel` (XP/min) |
| `abilities` | `AbilityModel` (cooldowns), `ArcherBeastModel`, `ShamanTotemModel`, `ShamanMaskModel`, `ShamanSummonModel`, `CastedAbilityModel` ; barres `bossbars.*` (ManaBank, BloodPool, Focus, Corrupted, Momentum, HolyPower…) |
| `abilitytree` | `AbilityTreeModel`, `AbilityTreeInfoRegistry` (abilities_v2), `parser.AbilityTreeParser`, `AbilityTreeContainerQueries` |
| `statuseffects` | `StatusEffectModel` : effets lus dans le tab list |
| `bonustotems` | `BonusTotemModel` (totems mob/gathering) |
| `gambits` | `GambitModel` : gambits de raid actifs |
| `combat` | `CombatModel` : cible, debuffs (labels), dégâts infligés |
| `damage` | pas de paquet `models.damage` ; les dégâts passent par `combat` et les types `stats.type.DamageType` |
| `bonuses` | pas de paquet `models.bonuses` ; voir `SetBonus` / `SetInstance` |
| `token` | `TokenModel` : gatekeepers |
| `worlds` | `WorldStateModel` (`WorldState` NOT_CONNECTED, CONNECTING, INTERIM, HUB, CHARACTER_SELECTION, WORLD), `ServerListModel`, `BombModel` (bombes serveur), `StreamerModeModel` |
| `activities` | `ActivityModel`, `quests.QuestModel` (quests.json), `discoveries.DiscoveryModel` (+ wiki), `caves.CaveModel`, `worldevents.WorldEventModel` ; `ActivityType`, `Dungeon`, `WorldEvent`, HUD tracker (`ActivityTrackerScoreboardPart`), `DialogueHistoryQueries` |
| `objectives` | `ObjectivesModel` : objectifs quotidiens et de guilde (scoreboard) |
| `beacons` | `BeaconModel` → `Beacon`, `BeaconMarker` (entités), `BeaconKind` |
| `marker` | `MarkerModel` : agrège des `MarkerProvider` (dont `UserWaypointMarkerProvider`) → `getAllMarkers`, `getAllPois` |
| `lootrun` | `LootrunModel` (`LootrunningState` NOT_RUNNING, CHOOSING_BEACON, IN_TASK ; `LootrunTaskType` LOOT, SLAY, TARGET, DESTROY, DEFEND, UNKNOWN), `LootrunBeaconModel` (lootrun_tasks_named_v2), `MissionModel` (`MissionType`), `TrialModel` (`TrialType`), `LootrunRewardModel` |
| `raid` | `RaidModel` ; `raids.*` (NOG, NOL, TCC, TNA, The Wartorn Palace), `RaidInfo`, `RaidRoomInfo`, `HistoricRaidInfo` |
| `war` | `WarModel`, `GuildWarTowerModel` (bossbar de tour, aura/volley) |
| `territories` | `TerritoryModel` (API + Athena + advancements de la carte de guilde), `GuildAttackTimerModel`, `TerritoryInfo` |
| `guild` | `GuildModel` : membres, rangs, messages ; API Wynncraft + `guildList` Athena |
| `players` | `PlayerModel` (`WynntilsUser`, détection NPC/ghost), `FriendsModel`, `PartyModel` |
| `npc` | `NpcModel` + labels |
| `dialogue`, `cutscene` | `DialogueModel` (action bar), `CutsceneModel` |
| `mount` | `MountModel` (mount_colors), `MountStat`, action bar |
| `timetrials` | `TimeTrialModel` |
| `seaskipper`, `teleportscroll` | destinations et passes ; charges et recharge |
| `housing`, `emote`, `festival` (types seuls), `wynnalphabet` | état housing, emotes favorites, festivals, translittération Wynnic/Gavellian |

## 3. `services/itemfilter` — recherche d'items

Fichiers : `ItemFilterService`, `type/{ItemSearchQuery, ItemStatProvider, StatFilter, StatFilterFactory, StatProviderAndFilterPair, StatProviderFilterMap, SortInfo, SortDirection, StatValue, ItemProviderType}`, `filters/{Any, Ranged, Percentage, Boolean, String}`, `statproviders/*`.

### 3.1 Grammaire

```
requête  := token (' ' token)*
token    := clé ':' valeurs      // filtre
          | 'sort:' tri          // tri
          | texte                // recherche dans le nom
valeurs  := valeur (',' valeur)*                 // OU
tri      := ['^'] stat (',' ['^'] stat)*
valeur   := '*' | N | A-B | >N | >=N | <N | <=N
          | N% | A-B% | >N% | >=N% | <N% | <=N%  // StatValue seulement
          | true | false | texte | "texte exact"
```

- Découpage sur l'espace uniquement : **pas d'espace possible dans une valeur**, même entre guillemets (utiliser `_`, p. ex. `attackSpeed:Super_Fast`).
- **Il n'existe ni `!`, ni `&`, ni `|`, ni `..`, ni parenthèses, ni négation.** La plage s'écrit `A-B`.
- Clés et alias insensibles à la casse. Les clés sont filtrées par les `supportedProviderTypes` de l'écran.
- `clé:` sans valeur : surlignée, aucun filtre ajouté.
- Clé inconnue ou valeur invalide : ajoutée à `errors`, coloriée en rouge, **ignorée** (le reste s'applique).

### 3.2 Logique

- **ET** entre stats différentes.
- **OU** entre valeurs d'une même stat, qu'elles viennent d'une virgule ou de tokens répétés (`level:>=80 level:<=90` est un OU : écrire `level:80-90`).
- Texte libre : les tokens sont rejoints par un espace puis cherchés en sous-chaîne, sans casse, dans le nom (`NamedItemProperty`, sinon hover name).
- Un item sans valeur pour une stat filtrée ne matche pas.

`matches(query, stack)` : requête sans filtre ni texte → `true` ; stack vide ou sans `WynnItem` → `false` ; sinon filtres ET nom.
`filterAndSort` : applique `matches`, **retire les items sans valeur pour une stat de tri**, puis trie par critères successifs. Par défaut DESCENDANT (plus grand d'abord), `^` = ASCENDANT. `rarity` trie par ordre de l'enum `GearTier`.

### 3.3 Types de filtres (ordre d'essai par type de valeur)

| Type | Factories | Sémantique |
|---|---|---|
| `Integer` | Any, Ranged | bornes incluses ; `>N` = ≥N+1 |
| `CappedValue` | Any, Ranged | compare `current()` |
| `StatValue` | Any, Ranged, Percentage | Ranged : valeur réelle si connue, sinon **intersection** avec la plage possible. Percentage : faux si non révélé |
| `Boolean` | Boolean | `true` / `false` |
| `String` | Any, String (fallback) | sous-chaîne sans casse ; `"x"` = égalité sans casse |

Nombres négatifs acceptés (`-10--5`). Deux défauts à connaître dans `PercentageStatFilter` : `<N%` utilise `Float.MIN_VALUE` comme borne basse (positif minuscule), ce qui exclut 0 % ; `asString()` écrit `min` au lieu de `max` pour `<=`.

### 3.4 Stat providers (nom = classe sans `StatProvider`, en lowerCamel)

Ordre d'enregistrement : prix → constantes → métiers → dynamiques → favori → montures → territoires.

| Clé | Type | Source / portée |
|---|---|---|
| `price` | Int | prix TM Silverbull (VALUED) |
| `totalPrice` | Int | silverbull × quantité |
| `tradeAmount` | Int | quantité en vente |
| `emeraldValue` | Int | valeur en émeraudes |
| `level`, `lvl` | Int | Leveled |
| `rarity` | String | `GearTier` |
| `itemType` | String | nom de classe sans `Item` (`Gear`, `Charm`, `Tome`, `Powder`…) |
| `gearType` | String | Helmet, Chestplate, Leggings, Boots, Ring, Bracelet, Necklace, Spear, Wand, Dagger, Bow, Relik |
| `countedItem` | Int | pile |
| `durability`, `uses` | Capped | |
| `tier` | Int | NumberedTier (powder, pouch, outil…) |
| `class` | String | classe requise |
| `gearRestriction` | String | `GearRestrictions` |
| `majorId` | String | nom du Major ID |
| `powderSlots` | Int | GearItem |
| `attackSpeed` | String | avec `_` |
| `averageDps` | Int | armes |
| `health` | Int | armures (gear et crafted) |
| `target` | String | scroll / donjon |
| `tomeType` | String | `TomeType` |
| `woodcutting`, `mining`, … | Bool | un par `ProfessionType` |
| `qualityTier` | Int | ingrédients, matériaux |
| `duration` | Int | consommable crafted |
| `ingredientEffectiveness<Position>` | Int | un par `IngredientPosition` |
| `chargesModifier`, `durabilityModifier`, `durationModifier` | Int | ingrédients |
| `overall` | Int | qualité globale (tronquée), gear identifié |
| `<skill>` (`defence`/`defense`) | Int | baseValue du bonus de compétence |
| `<skill>Req` (`defenseReq`) | Int | prérequis |
| `<apiName>` de chaque `StatType` | StatValue | gear et ingrédients ; alias `defense` ↔ `defence` |
| `favorite`, `fav` | Bool | |
| `mountType`, `mountName`, `mountPotential`, `mountPrimaryColor`, `mountSecondaryColor`, `mountEnergy`, `mount<Stat>` | divers | montures |
| `name`, `overallProduction`, `<ressource>`, `<ressource>Storage`, `<upgrade>`, `defense`, `upgradeCount`, `treasury`, `alert` | divers | TERRITORY uniquement |

La résolution prend le **premier** provider enregistré compatible : les collisions de noms se règlent par l'ordre et le `ItemProviderType`.

`ItemProviderType` : GENERIC, GEAR, GEAR_INSTANCE, INGREDIENT, MATERIAL, MOUNT, VALUED, COUNTED, TIERED, DURABLE, PROFESSION ; TERRITORY est « spécial » (exclu de `normalTypes()`).

Autres API : `getItemFilterString(...)` (forme canonique), `presets` persistés, `getValidInputs()` / `getExpectedRange()` / `getGuideCategory()` pour l'UI. Consommateurs : écrans guides, `ItemFilterScreen`, `ItemSearchWidget`, résultats du Trade Market, `ContainerSearchFeature`, gestion des territoires.

Exemples :
```
rarity:mythic,fabled level:80-105 overall:>=90 sort:overall
gearType:spear rawStrength:>5 walkSpeed:>=80% sort:^price
```
Pour une stat, `N%` filtre la qualité du roll (0–100 %), pas la valeur de la stat ; il faut un item identifié.

## 4. `services/itemweight`

`ItemWeightService` télécharge `dataAthenaItemWeights` :
```json
{ "wynnpool": { "<item>": { "<nomPoids>": { "<statApiName>": 0.4 } } },
  "nori":     { ... } }
```
Type : `ItemWeighting(weightName, identifications: LinkedHashMap<apiName, poids>)`, trié par poids décroissant. `ItemWeightSource` : NONE, WYNNPOOL, NORI, ALL (seuls WYNNPOOL et NORI sont des sources de données).

Score (`calculateWeighting`) :
```
pour chaque stat pondérée présente (valeur réelle ET plage) :
  p = StatCalculator.getPercentage(...)
  si poids < 0 : p = 100 - p
  somme += p * |poids| ; total += |poids|
score = somme / total        (0 si total = 0)
```
Les stats absentes de l'item sont exclues du numérateur et du dénominateur. `getStatWeights` renvoie `(poids×100, pourcentage)` par stat, sans inversion pour les poids négatifs. Consommateur : `IdentifiableTooltipBuilder`.

## 5. Carte

### 5.1 `services/map`
- `MapService` : `maps.json` → liste `{name, url, path, x1, z1, x2, z2, md5}` ; chaque PNG est téléchargé depuis la source de téléchargement + `path`, mis en cache sous `maps/<md5>.png`. API : `getMapsForBoundingBox/Circle`, `isPlayerInMappedArea`.
- `MapTexture` : conversions monde ↔ texture.
- `PoiService` (ancien système) : places, services crowdsourced, combat locations, caves, gathering nodes, materials ; fournisseurs de POI personnalisés.
- `pois/` : `Poi` → `IconPoi`, `StaticIconPoi`, `DynamicIconPoi`, `LabelPoi`, `ServicePoi`, `CombatPoi`, `GatheringNodePoi`, `CustomPoi`, `WaypointPoi`, `MarkerPoi`, `PointerPoi`, `TerritoryPoi`, `ManageTerritoryPoi`, `SeaskipperDestinationPoi`, `PlayerPoiBase` (+ MainMap/MiniMap).
- `type/` : `DisplayPriority`, `ServiceKind`, `CombatKind`, `TerritoryFilterType`, `TerritoryInfoType`, `CustomPoiProvider`.

### 5.2 `services/mapdata` (nouveau modèle déclaratif)
- Données : `MapFeature` (featureId, categoryId, attributes?, tags) → `MapLocation` (point), `MapPath` (liste), `MapArea` (polygone) ; `MapCategory` (id hiérarchique `a:b:c`, nom, attributs) ; `MapIcon` (id, texture, taille).
- `MapAttributes` : priority, level, label, description, labelVisibility/Color/Shadow, iconId/Visibility/Color/Decoration, hasMarker, markerOptions, fillColor, borderColor, borderWidth. Les chemins n'ont ni icône ni remplissage ; les zones pas d'icône ni marker ; les points pas de fill/border.
- `MapVisibility(min, max, fade)` selon le zoom ; `MapMarkerOptions(minDistance, maxDistance, fade, beaconColor, hasLabel, hasDistanceLabel, hasIcon)`.
- `MapAttributesResolver` : fusion attributs de la feature → catégories parentes → défauts, plus `MapDataOverrideProvider` ; résultat en cache.
- Providers intégrés : `CategoriesProvider`, `MapIconsProvider`, `ServiceListProvider` (service_mapfeatures), `CombatListProvider` (combat_mapfeatures), `PlaceListProvider` (place_mapfeatures).
- Providers JSON (`JsonProvider`, format `{version, features, categories, icons}`) : BUNDLED, LOCAL, REMOTE ; liste persistée, préfixes `built-in:`, `bundled:`, `local:`, `online:`.
- Features intégrées : `ServiceLocation`, `CombatLocation` (boss-altar, cave, dungeon, lootrun-camp, time-trial, grind-spot, raid, shrine…), `PlaceLocation` (province, city, town-or-place), `TerritoryArea`, `WaypointLocation`, `FoundChestLocation`.
- IDs de catégories : `wynntils:service:…`, `wynntils:content:…`, `wynntils:place:…`, `wynntils:personal:waypoint`, `wynntils:territory`, `wynntils:player:…`.
- `MapFeatureRenderer` : rendu et hover.

## 6. Autres services

### `lootrunpaths`
- `LootrunPathsService` : `LootrunState` RECORDING, LOADED, DISABLED ; start/stop, notes, coffres, undo, chargement ; dossier de stockage `lootruns/`.
- Format JSON (`LootrunPathFileParser`) : `points[{x,y,z}]`, `chests[{x,y,z}]`, `notes[{location (ou position), note: Component JSON}]`, `date`.
- `LootrunCompiler` : ré-échantillonnage, découpage par chunk, couleurs cycliques (rouge, or, jaune, vert, bleu, `0x3f00ff`, violet), simplification 2D de la polyligne. `LootrunRenderer` : rendu monde.

### `athena`
- `WynntilsAccountService` : GET clé publique → clé secrète chiffrée et « join » de session → POST `responseEncryption {key, username, version}` → `authToken`, ensuite envoyé en header `authToken`.
- `UpdateService` : dernière version, changelog, téléchargement dans `updates/`. `CompatibilityService` : compatibilité version Wynncraft/mod (action bar).

### `hades` (présence temps réel)
- `HadesService` : connexion à `io.wynntils.com:9000` (bibliothèque Hades), authentification avec le token Athena ; statut toutes les 2 ticks, ping 1000 ms ; reconnexion 5–30 s puis backoff 60 s → 300 s max.
- Envoie position/vie/mana, monde, gear partagé (`GearShareOptions`), listes amis/party/guilde, pings (`PlayerPingData`). `HadesUserRegistry` / `HadesUser` reçoivent les autres joueurs ; `PlayerRelation` FRIEND, GUILD, PARTY, OTHER.

### Le reste
| Service | Rôle |
|---|---|
| `chat` | `ChatTabService` : un `ChatComponent` par `ChatTab` (dont `customRegexString`), routage par `RecipientType`, non-lus ; remplace `gui.chat` par `WrappingChatComponent` |
| `favorites` | ensemble de **noms** (stocké dans `ItemFavoriteFeature.favoriteItems`), `revision` ; couvre aussi pouches et gear boxes contenant un favori |
| `loadout` | `LoadoutService` ; `Loadout(name, type, skillPoints, tomes, abilityTree, aspects, favorited)`, `LoadoutType` SKILL_POINT, ABILITY_TREE, ASPECT, BUILD ; `LoadoutSaveStep`/`LoadStep` asynchrones |
| `statistics` | `StatisticsService` + `StatisticsCollectors` (événements) ; `StatisticKind` (dégâts, sorts, mythiques, lootruns, raids, time trials, guerres, annihilations, caches), par personnage et global |
| `itemrecord` | `SavedItem(base64, categories, itemStack)` : items sauvegardés via l'encodage §1.5 |
| `itemfilter`, `itemweight` | §3, §4 |
| `leaderboard` | badges de classement (Athena) |
| `ping` | latence |
| `resourcepack` | préchargement et détection du pack Wynncraft |
| `cosmetics` | capes et elytres Wynntils |
| `custommodel` | `model_data.json` : clés → custom model data (`getFloat`, `getRange`) |
| `destination` | abréviations de destinations |
| `discord` | Rich Presence |
| `hint` | astuces périodiques |
| `secrets` | secrets utilisateur (`WYNNCRAFT_API_TOKEN`) |
| `splashes` | splash texts |
| `stopwatch` | chronomètre |
| `wiki` | ouverture wiki, résolution des redirections |

## 7. Sources de données externes

`resources/assets/wynntils/urls.json` (version 13) associe un id à `{url, md5?, path?, method?, arguments?, encoding?}` ; `core.net.UrlId` énumère les ids utilisés par le code. Préfixes : `api` (appel dynamique), `data` (JSON cacheable), `link` (navigateur).

`core.net.UrlManager` : lit le `urls.json` embarqué, le cache local, puis la version distante `dataStaticUrls` (`cdn.wynntils.com/static/Data-Storage/urls.json`) ; URL surchargeable ; `DownloadSource` configurable. `NetManager` met en cache dans `cache/` et vérifie le md5 quand il est fourni. Paramètres sous la forme `%{nom}`.

### 7.1 Wynncraft (API v3 officielle)
| Id | URL (`https://api.wynncraft.com/v3/…`) |
|---|---|
| dataWynncraftPlayer / …FullResults | `player/{username}` / `?fullResult` |
| dataWynncraftGuild | `guild/{name}` |
| dataWynncraftLeaderboard | `leaderboards/{type}?resultLimit=9` |
| dataWynncraftTerritoryListV3 | `guild/list/territory` |

L'API Wynncraft ne sert **pas** la base d'items à Wynntils : gear, ingrédients, etc. viennent du CDN Wynntils.

### 7.2 Athena (`https://athena.wynntils.com`)
- `auth/getPublicKey`, `auth/responseEncryption`, `user/getInfo`, `crash/report`
- `version/latest/{stream}`, `version/changelog/{old}/{new}`, `v2/…`
- `cache/get/{guildList, itemWeights, leaderboard, serverList, territoryList[?show=…], lootPools, worldEvents}` (`lootPools` et `worldEvents` sont dans `urls.json` mais absents de `UrlId`)

### 7.3 Données statiques (`https://cdn.wynntils.com/static/`)
- **`Reference/`** : gear, ingredients, materials, tools, charms, tomes, sets, aspects, abilities_v2, quests, caves, places, services, maps, id_keys, gathering_nodes, combat_mapfeatures, place_mapfeatures.
- **`Data-Storage/`** : model_data, item_obtain_v2, material_conversions, shiny_stats, lootrun_tasks_named_v2, combat_locations, destinations, hint_messages, seaskipper_destinations, service_mapfeatures, services_crowdsourced, mount_colors, splashes, texture_and_fingerprint_hashes_v2, item_display_model_data, urls.
- Présents dans `urls.json` sans `UrlId` (hérités ou non consommés) : advanced_gear, advanced_ingredients, recipes, wynnbuilder(+custom_item_fields), major_ids, item_sets, mount_food, ingredient_skins, abilities v1, etc.

### 7.4 Autres
- Temps réel : Hades `io.wynntils.com:9000`.
- Wiki : `wynncraft.wiki.gg` (découvertes, quêtes, liens).
- Liens : wynncraft.com (item, stats), data.wynntils.com, wynnbuilder.github.io, account.wynntils.com, Discord, Patreon, status.wynntils.com.
- `translate.googleapis.com` (id `apiGoogleTranslation`, absent de `UrlId`).

## 8. Pistes pour le portage Rust (wynntils-horizon)

1. Priorité : `StatType`/`StatCalculator` (fonctions pures, faciles à tester), puis `GearInfo` depuis `gear.json` + `id_keys.json`, puis l'annotation d'items.
2. `itemfilter` est autonome : table `nom → extracteur`, `HashMap<provider, Vec<filtre>>` (ET de OU). Décider explicitement s'il faut reproduire les défauts de §3.3.
3. Regex de titres et glyphes : à revalider sur des dumps réels à chaque mise à jour Wynncraft.
4. Athena et Hades sont des services privés Wynntils (authentification, serveur tiers) : vérifier les conditions d'usage avant de s'y connecter. Même question pour le CDN statique.

## 9. Non lu ou à vérifier

- Rendu des tooltips (`handlers.tooltip`) et affichage éventuel des étoiles (aucune logique trouvée).
- `WynnItemParser` et les regex des annotators.
- Détail des transformers d'encodage et format binaire.
- Logique interne de la plupart des models de §2.
- `TerritoryModel`/`GuildModel` au-delà de leurs sources.
- Schémas JSON des fichiers statiques (seuls ceux de maps, itemWeights et lootruns sont décrits ici d'après le parseur) ; aucun fichier distant n'a été téléchargé.
