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

## Commiter

Un seul commit, message identique au titre ci-dessus, sans les pièces et sans
archive. Le référentiel se relit ligne à ligne ou ne se relit pas.
