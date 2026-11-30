# Spécification technique — EP-004-S15

**Story :** Éditer un budget en brouillon — `PUT /budgets/{id}` corrige réellement l'exercice d'un budget au statut `draft`, sous garde de mutabilité, avec une ligne d'audit.

**État :** NON IMPLÉMENTÉ — l'endpoint existe et répond `204` sans rien modifier
**Épic :** EP-004 — Budget & Charges
**Réf. :** [PRD - Budget et charges.md](../product/PRD%20-%20Budget%20et%20charges.md) | ADR-009, ADR-013
**Stories liées :** EP-018-S06 (Pattern B sur `budget` / `budget_line`), EP-018-S08 (module `domain/journal`)

---

## 1. Quoi

`PUT /budgets/{id}` est déclaré dans `api/mod.rs`, exposé au syndic, et **ne fait rien** : il authentifie, vérifie le rôle, et renvoie `NO_CONTENT`. Un client qui appelle cet endpoint croit avoir modifié un budget ; rien ne change, et aucune ligne d'audit n'est écrite.

Un budget ne porte qu'un champ éditable : son **exercice** (`fiscal_year`). Tout le reste suit son cycle de vie — `status` par `approve` / `close`, `parent_budget_id` par `create_rectificatif`, `approval_meeting_id` par l'approbation. Les lignes budgétaires, elles, s'éditent déjà (`PUT /budgets/{id}/lines/{lid}`) sous verrou optimiste et sont auditées.

La story rend l'endpoint honnête : soit il modifie réellement ce qu'il annonce, soit il disparaît. Le choix retenu est de l'implémenter — supprimer une route publique documentée est un changement d'API cassant, et corriger une année mal saisie avant approbation est un besoin réel (l'unicité est par exercice).

## 2. État actuel du code

| Élément | Emplacement | État |
|---|---|---|
| Route | `backend/src/api/mod.rs` — `.route("/budgets/{id}", get(budget::get).put(budget::update))` | déclarée |
| Handler | `backend/src/api/budget.rs` — `async fn update(_id, _input)` | **stub, `NO_CONTENT`** |
| Client frontend | `frontend/src/api/index.ts` — `budgetsApi` | aucune méthode d'édition de budget |
| Garde de mutabilité | `backend/src/db/budget.rs` — `ensure_budget_is_mutable` | existe, utilisée par les lignes |
| Audit | `domain::journal::route` — `(Budget, Update)` → `AuditSink` | routé, émis par `close` et `approve` |

## 3. Modèle de données

Aucune migration. Contrainte à respecter : l'unicité `(building_id, fiscal_year)` sur les budgets **approuvés** existe déjà (Pattern B d'EP-018-S06) ; changer l'exercice d'un brouillon ne doit pas violer la contrainte ni collisionner avec un autre brouillon du même exercice.

Cas à trancher à l'implémentation : si deux brouillons du même exercice sont autorisés aujourd'hui, la mise à jour doit refuser la collision avec l'erreur de conflit existante du module plutôt qu'avec une erreur 500 de contrainte.

## 4. Backend

`db::budget::update_fiscal_year(pool, budget_id, building_id, fiscal_year, actor_id)` :

1. `pool.begin()`, lecture `SELECT status::text, fiscal_year … FOR UPDATE` ;
2. `NotFound` si absent ; refus `validation_code("errors.immutability.frozen")` si le statut n'est pas `draft` ;
3. `UPDATE budget SET fiscal_year = $3, updated_at = NOW()` ;
4. `journal::emit(Event::audit(_, building_id, actor_id, EntityType::Budget, id, Action::Update, old_values {fiscal_year}, new_values {fiscal_year}))` ;
5. `commit`.

Le handler transmet `Some(auth.user_id)` et renvoie `200` avec le budget à jour (le client a besoin de la nouvelle valeur ; `204` masquait déjà le problème).

## 5. Frontend

Deux ajouts minimaux, sans nouvelle vue : `budgetsApi.update(id, { fiscal_year })` dans `api/index.ts`, et l'édition de l'exercice dans `BudgetView` pour un budget au statut `draft` (champ numérique pré-rempli + enregistrement). Aucun autre champ n'est éditable à ce niveau.

## 6. Cas limites

- Budget `approved` ou `closed` : `409 errors.immutability.frozen`, aucune écriture.
- Exercice identique à la valeur courante : pas d'appel inutile côté client ; si appelé, aucune ligne d'audit n'est écrite (rien n'a changé).
- Collision avec un autre budget du même exercice : erreur de conflit explicite, pas de `500`.
- Budget d'un autre immeuble : `404` (scope `building_id` de l'utilisateur).

## 7. Critères d'acceptation

- AC-1 : `PUT /budgets/{id}` sur un brouillon change effectivement `fiscal_year` et renvoie le budget à jour.
- AC-2 : une ligne `(budget, UPDATE)` est écrite, avec l'ancien et le nouvel exercice.
- AC-3 : un budget non brouillon est refusé en `409`, sans écriture.
- AC-4 : l'endpoint n'accepte aucun autre champ modifiable.
- AC-5 : le stub ne subsiste pas — aucun handler ne répond `NO_CONTENT` sans effet.

## 8. Plan de tests

Étendre `budget_audit_test.rs` (déjà en place) plutôt que créer un fichier : un cas de succès (changement d'exercice + ligne d'audit avec `old_values` / `new_values`), un cas de refus sur budget approuvé, un cas de collision d'exercice.

## 9. Ordre d'implémentation

1. `db::budget::update_fiscal_year` avec sa garde et son émission d'audit.
2. Handler réel + corps de requête typé (`{ fiscal_year }`).
3. Cas de test dans `budget_audit_test.rs`.
4. Méthode cliente + édition dans `BudgetView` (statut `draft` uniquement).
5. Mise à jour du statut dans `EPICS.md` et de la ligne `budget` dans `ARCHITECTURE.md` si le comportement documenté change.
