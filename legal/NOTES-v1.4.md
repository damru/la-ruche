# Référentiel des délais — note de version

## v1.4 — 2026-12-18 (version déclarée, à commiter)

**Décision de Damien** : l'application suit les évolutions de la loi. Aucune copie
versionnée des textes légaux n'est conservée dans le dépôt.

**Retiré**

- `pieces_brutes` → `null` ; les 15 pièces de `raw-openlegi/` ne sont pas livrées.
  Elles restent le matériau de travail de Jan, hors dépôt et hors périmètre.
- `rule.legal_piece_hash` (clé étrangère vers `raw/`) : sans objet.
- Le seed de pièces d'**EP-022-S06** : supprimé. S06 se réduit au versionnement
  des règles.
- L'archive `legal-referential-v1.3.tar` : supprimée. Son empreinte `8b847788…c5e568f3`
  est **retirée** — elle n'est plus reproductible et ne doit être épinglée nulle part.

**Ajouté** — bloc `citation_policy`

- résolution en direct de chaque citation par son identifiant Légifrance
  (LEGIARTI / JURITEXT) ; `verified_at` porte la date de dernière vérification humaine ;
- **veille** : un job périodique non bloquant re-résout les 14 identifiants cités
  (10 textes, 4 décisions) et alerte sur toute modification ou disparition ;
- **non-rétroactivité** : un délai déjà commencé n'est ni allongé ni raccourci par
  une modification de la loi. Le moteur calcule des échéances nouvelles, il ne
  réécrit pas une échéance en cours.

**Inchangé** : 7 règles, 18 vecteurs, bloc `calendar` (art. L3133-1 et L3134-13 du
code du travail, condition communale du Vendredi saint), `check.py` rend 0.

| Fichier | octets | sha256 |
|---|---|---|
| `deadlines.json` | 20917 | `c93ece902d7eedfb28347a67fd2e98b0b339bf46ed2f156a1e958fb7f9243698` |

## v1.3 — non commitée, superseded

Ajoutait le bloc `calendar` et les 15 pièces brutes. **Ne pas épingler** : elle n'a
jamais été commitée, son archive n'existe plus, et son contenu (les copies de textes)
est précisément ce que la v1.4 retire. Son arbre est conservé hors dépôt par @dewey
(`Légal/v1.3-contenu-archive/`) à titre d'historique, pas de preuve.

## v1.1 / v1.2 — non conservées

Écrasées en place avant que la règle « une version ne s'édite pas » ne soit posée.
Aucune empreinte vérifiable n'en subsiste. C'est l'origine de la règle.

## Amendement du 2026-12-18 (avant merge de #235) — retrait de `gen.py`

**Octets antérieurs de cette note** : `251ba5d73a0edde13e09ae1718bfcb20d07cce37d58e727c037c5296159c99ad`.
Consigné ici, et non remplacé en silence, pour que cette note ne fasse pas ce qu'elle
interdit ailleurs : la règle « une version ne s'édite pas » s'applique d'abord à celui
qui l'écrit. La note n'était pas publiée (PR #235 ouverte, rien de mergé) ; l'amendement
est donc déclaré, pas caché.

**`legal/gen.py` est retiré du dépôt.** Trois constats, mesurés :

- il ne peut pas reproduire le référentiel : aucune logique Alsace-Moselle
  (`grep -ci "alsace\|L3134\|commune"` → 0), donc 2 des 18 vecteurs lui échappent ;
- il ne produit pas l'artefact qu'il a l'air de produire : aucun `json.dump`, aucun
  accès en écriture à `deadlines.json` — il imprime, il ne génère pas ;
- un fichier qui ne peut plus dire la vérité et qu'on peut exécuter en croyant qu'il
  la dit est un piège, pas une trace.

**Ce qui est conservé, et pourquoi** : son empreinte, comme **preuve d'antériorité**.

| Fichier | octets | sha256 | mtime |
|---|---|---|---|
| `gen.py` (retiré) | — | `0a9c04236d48f8470da960c57d62e754671ab58388c17224ffb51eeed102da32` | 17:10:34 |
| `check.py` | — | `207f930a19455dcce1c11fd75d16bbcde72460b6849077153b9d4a1bc2b83026` | 17:26:30 |

`gen.py` précède `check.py` de seize minutes et n'a jamais produit le JSON : les
18 valeurs attendues ont donc été dérivées **avant** qu'il existe un vérificateur,
puis re-dérivées par lui depuis les règles déclarées. `check.py` est une
**re-dérivation indépendante**, pas une tautologie qui compare un fichier à sa propre
sortie. Sans cette phrase et cette empreinte, personne ne pourrait plus distinguer
les deux cas — et c'est la seule chose que `gen.py` avait encore à dire.

## Amendement du 2026-12-18 (avant merge de #235) — ce que la CI a exigé des scripts

Deux empreintes déclarées plus haut sont mortes dans la même nuit. Elles sont nommées
ici plutôt que remplacées en silence : c'est la règle que cette note applique ailleurs.

| Fichier | empreinte morte | empreinte vivante | cause |
|---|---|---|---|
| `legal/check.py` | `207f930a…3026` | `3c3ba0fc…3e1d` | il ouvrait `deadlines.json` relativement au répertoire courant : `python3 legal/check.py` depuis la racine rendait un `FileNotFoundError`, et le job CI aurait dépendu d'un `cd` implicite. Il résout désormais son propre répertoire ; aucune règle, aucun vecteur modifié. |
| `legal/check_version.py` | `1f241e89…42ab` | `e798037d…5cd8` | un commit nommé mais absent du clone était une **note**, donc un ancrage non vérifiable restait vert — le défaut même que l'ancrage existe pour fermer. C'est une erreur, et le job CI clone en profondeur complète. |
| `legal/gen.py` | `0a9c0423…da32` | — | retiré du dépôt, voir ci-dessus. |

**Ancrage et append-only ne se recouvrent pas.** `check_version.py` lit l'**état** :
les octets présents sont ceux du dernier enregistrement, et le commit que chaque ligne
nomme porte bien ces octets. `scripts/check_version_history.py` lit l'**historique**,
commit par commit : aucune ligne du registre n'a été retirée ni réécrite. Le second
voit ce que le premier ne peut pas voir — une ligne ajoutée puis réécrite dans la même
branche, invisible dans un diff `base...head`. Une seule complétion est tolérée : la
quatrième colonne, née `null` parce que le commit qui la contient n'existait pas encore,
peut être remplie une fois, à condition que version, sha256 et date restent identiques
à l'octet. Tout le reste est un échec.

## Commiter

Un seul commit, message identique au titre ci-dessus, sans les pièces et sans
archive. Le référentiel se relit ligne à ligne ou ne se relit pas.
