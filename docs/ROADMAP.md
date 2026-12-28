# Roadmap — Wynntils Horizon

Feuille de route incrémentale pour reconstruire les fonctionnalités clés de Wynntils en Rust natif sur Horizon (Minecraft 26.4.1).

---

## Phase 0 — Validation terrain sur Wynncraft (Prérequis critique)

**Objectif** : valider le fonctionnement d'Horizon 26.4.1 en conditions réelles sur `play.wynncraft.com` et collecter de vraies captures de données serveur pour calibrer nos parseurs.

- Vérifier que `play.wynncraft.com` accepte le protocole 779 (26.4.1) et que la connexion est stable.
- Vérifier le rendu du resource pack serveur de Wynncraft (polices PUA, modèles d'items, menus coffres, entités d'affichage).
- Capturer des échantillons réels : actionbar (hors combat, en combat, incantation de sort), scoreboard sidebar (quête, territoire, événement), tab list, messages de chat, tooltips d'items identifiés et non identifiés.
- Ajuster les parseurs de la Phase 1 (`actionbar.rs`, `sidebar.rs`, `tab_list.rs`) sur ces captures réelles.

**Critère de fin** : le panneau HUD Phase 1 affiche les vraies valeurs (HP, Mana, sort, monde WCxx, quête) en direct sur Wynncraft sans erreur ni artefact.

---

## Phase 1 — Socle, architecture & premier HUD ✅ (Terminé)

**Objectif** : poser une base propre, compilable, testée et livrable en `.hmod` 100 % `mod_api`.

- Projet natif Horizon 26.4.1 (`horizon-mod.toml`, SDK `.horizon/sdk/`, `cargo-horizon-mod` à jour).
- Couche `src/core/` pure Rust (détection Wynncraft, nettoyage texte/PUA, parseurs actionbar/sidebar/tab list, `WynnState`, 42 tests unitaires).
- Couche `src/features/` : synchronisation cadencée (`sync.rs`), overlay HUD (`wynntils_horizon:status`), commandes client `/wynn status`, `/wynn hud toggle`, `/wynn demo on|off`.
- Build `.hmod` propre, `clippy -D warnings`, `fmt`, et vérification visuelle en jeu (mode démo).

---

## Phase 2 — Items, Tooltips, Conteneurs & Macros de sorts (Plus forte valeur ajoutée)

**Objectif** : apporter immédiatement les fonctionnalités QoL les plus utiles au quotidien sur Wynncraft.

1. **Base de données & cache API Wynncraft v3** :
   - Téléchargement asynchrone + cache disque du catalogue d'items (`/v3/item/database`) avec leurs plages min/max d'identifications.
2. **Parseur d'items & enrichissement de tooltips (`item_tooltip`)** :
   - Reconnaître les types d'items Wynncraft (Gear, Weapons, Accessories, Ingredients, Powders, Tomes, Charms, Crafted, Unidentified).
   - Parser les statistiques identifiées, calculer le pourcentage de roll par stat et le score global (`[87.4%]`), afficher les bornes `[min - max]` et les étoiles (`***`).
3. **Conteneurs enrichis (Inventaire, Banque, Trade Market, Coffres)** :
   - Surlignage coloré des items par rareté (`Mythic`, `Fabled`, `Legendary`, `Rare`, `Unique`, `Set`, `Crafted`) via `screen_render_background` / `item_icon_draw`.
   - Badges rapides sur les icônes (tier de poudre, niveau, non-identifié, verrouillé).
   - Verrouillage de slots (`item lock`) pour empêcher le drop / vente accidentel (`container_click` / `key_mapping_pre`).
   - Barre de recherche / filtrage dans la banque et les coffres (`screen_widgets` + `screen_char_typed_pre`).
4. **Macros de sorts (`spell_cast`)** :
   - Raccourcis dédiés (1er, 2e, 3e, 4e sort) déclenchant la séquence clic droit/gauche via `ClientHost::click_mapping` avec timing sûr (anti-spam, respect de la classe Archer/Autres).
5. **Persistance de configuration** :
   - Fichier de config local (`wynntils_horizon.toml`) sauvegardant les préférences HUD, couleurs, macros et slots verrouillés entre sessions.

**Critère de fin** : sur Wynncraft, les items affichent leurs % de roll dans les tooltips et leur halo de rareté dans l'inventaire/banque, les macros de sorts fonctionnent fiablement, et les réglages survivent au redémarrage.

---

## Phase 3 — Navigation, Monde 3D, Minimap & Carte interactive

**Objectif** : remplacer la navigation aveugle par des repères 3D, une minimap riche et une vraie carte interactive de Wynn/Gavel/Corkus/Silent Expanse.

1. **Waypoints & Beacons 3D (`render_level_stage` / `WorldDrawContext`)** :
   - Système de waypoints (personnels, quête suivie, mort, coffres, partage chat).
   - Rendu de beacons, flèches directionnelles et labels distance en 3D.
2. **Intégration Minimap Horizon (`minimap_markers`)** :
   - Injection des waypoints, POI (villes, donjons, raids, banques) et coéquipiers sur la minimap d'Horizon.
3. **Carte interactive plein écran (`screen_opening` + `DynamicTexture`)** :
   - Téléchargement/cache local des tuiles de la carte Wynncraft.
   - Upload GPU via `create_dynamic_texture` / `update_dynamic_texture_region`.
   - Écran plein écran zoomable/déplaçable avec filtres POI, recherche de lieux, territoires de guilde et pose de waypoints au clic.
4. **Chemins de Lootrun 3D** :
   - Import/export de fichiers de parcours, tracé de lignes 3D dans le monde (`WorldDrawContext`), détection des coffres à proximité.

**Critère de fin** : carte interactive fluide avec tuiles en cache, waypoints visibles sur la carte, la minimap et en 3D dans le monde.

---

## Phase 4 — Trackers avancés, Chat & Trade Market

**Objectif** : couvrir les activités endgame et le confort social/économique.

- **Chat avancé (`client_chat_received`)** : onglets de chat (Général, Guilde, Party, Whispers, Combat/Loot), filtrage anti-spam, partage d'items cliquables, timestamps.
- **Trackers HUD spécialisés** :
  - **Buffs & Cooldowns** (parsing statut/bossbar/actionbar).
  - **Lootrun Tracker** (défis actifs, boons, curses, temps restant, pulls).
  - **Raid Tracker** (salles, timers, objectifs).
  - **XP / Émeraudes / Profession Tracker**.
- **Trade Market & Banque** :
  - Historique de prix / aide à l'estimation, recherche rapide multi-pages, raccourcis d'achat/vente.
- **Remplacement propre du HUD vanilla** :
  - Masquage optionnel des barres vanilla (vie, faim, XP) via `gui_layer_pre` quand les barres Wynntils sont actives.

---

## Phase 5 — Éditeur d'overlays, Profils & Écosystème

**Objectif** : finitions, personnalisation poussée et intégrations externes optionnelles.

- **Éditeur visuel d'overlays** : drag-and-drop, redimensionnement, ancrage, opacité et thèmes pour chaque widget HUD (compatible clavier et manette via `screen_action_pre`).
- **Profils par personnage / classe**.
- **Intégrations optionnelles** : statut Discord/compagnons, WebSocket communautaire (type Hades/guilde via `websocket_open`), export/import de config.
- **Publication `.hmod`** : packaging propre, tests automatisés CI (GitHub Actions), documentation utilisateur complète.
