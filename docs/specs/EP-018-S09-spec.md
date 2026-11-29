# Spécification technique — EP-018-S09

**Story :** Auditer les actes d'assemblée et de gouvernance — chaque acte probant d'une assemblée (convocation, ouverture, clôture, feuille de présence, résolutions, votes, procès-verbal, signatures) et de la gouvernance (mandats, procédures judiciaires) écrit une ligne `audit_log`.

**État :** IMPLÉMENTÉ (backend)
**Épic :** EP-018 — Immutabilité comptable & auditabilité probante
**Réf. :** [LEGAL.md](../LEGAL.md) §3 (AG), §1.6 (mandats) | [PRD - Assemblée Générale.md](../product/PRD%20-%20Assembl%C3%A9e%20G%C3%A9n%C3%A9rale.md) | ADR-009, ADR-010, ADR-013
**Stories liées :** EP-018-S08 (module `domain/journal`), EP-021-S03 (endpoint `GET /audit` et UI)

---

## 1. Quoi

Une assemblée générale produit des actes dont la valeur est juridique : la convocation fait courir les délais de contestation, la feuille de présence établit le quorum, les votes fondent les décisions, le PV signé les rend opposables. Aujourd'hui, `db::assembly::*` modifie l'état sans écrire dans `audit_log` : qui a convoqué, qui a ouvert la séance, qui a corrigé une résolution après coup, rien n'est conservé.

Le même constat vaut pour les mandats (`governance_mandate`) et les procédures judiciaires (`judicial_proceeding`) : ce sont des actes datés qui engagent la copropriété.

## 2. État actuel du code

| Opération | Fonction | Tracé |
|---|---|---|
| Créer / modifier / supprimer une AG | `db::assembly::{create,update,delete_meeting}` | non |
| Convoquer / ouvrir / clôturer | `db::assembly::{call,start,close}` | non |
| Enregistrer la feuille de présence | `db::assembly::save_attendance` | non |
| Créer / modifier / supprimer / réordonner une résolution | `db::assembly::{create_resolution,update_resolution,patch_resolution_description,delete_resolution,reorder_resolutions}` | non |
| Voter / figer un résultat | `db::assembly::{cast_vote,finalize_resolution}` | non |
| Rattacher / signer le PV, notifier | `db::assembly::{attach_signed_minutes,sign_minutes,notify_minutes}` | non |
| Mandats (syndic, conseil) | `db::governance_mandate::{create,update,delete}` | non |
| Procédures judiciaires | `db::judicial_proceeding::{create,update,delete}` | non |

Seule la date de notification du PV est conservée en colonne (EP-003-S06) : c'est une donnée métier, pas une trace d'acte.

## 3. Modèle de données

Aucune table nouvelle. `audit_log` porte déjà `entity_type`, `entity_id`, `operation`, `changed_by`, `changed_at`, `old_values`, `new_values` et deux index (`entity_type, entity_id` et `building_id, changed_at`).

Le catalogue `domain::journal` s'étend :

- `EntityType` : `Assembly`, `Resolution`, `GovernanceMandate`, `JudicialProceeding` ;
- `Action` : `Call`, `Start`, `Close`, `Vote`, `Sign` (opérations probantes, majuscules), en plus de `Create` / `Update` / `Delete` déjà présents ;
- routage : chaque couple émis vers `AuditSink`, aucun vers la frise — ces actes ne concernent pas les résidents au quotidien.

## 4. Backend

Chaque fonction listée passe en transaction (`pool.begin()`), lit l'état antérieur sous `FOR UPDATE` quand la transition en dépend, écrit via `journal::emit(&mut *tx, &Event::audit(..))` puis commite. Le handler HTTP transmet `Some(auth.user_id)`.

Points de vigilance :

- **la feuille de présence est réécrite en bloc** (`save_attendance`) : l'ancienne et la nouvelle liste vont en `old_values` / `new_values`, sans quoi une correction de quorum serait invisible ;
- **le vote est nominatif** : la ligne d'audit porte `resolution_id`, le sens du vote et l'`unit_id`, jamais le nom du copropriétaire — la résolution de l'identité reste l'affaire de `user_account`, anonymisable ;
- **`reorder_resolutions`** ne modifie que l'ordre : une seule ligne d'audit avec l'ancien et le nouvel ordre, pas une par résolution ;
- **un brouillon d'AG** reste modifiable ; l'audit écrit quand même, c'est l'historique de préparation, pas une preuve de tenue.

## 5. Frontend

Aucun écran nouveau dans cette story : l'historique s'affiche via l'endpoint `GET /audit` livré par EP-021-S03. Une fois disponible, la vue de détail d'une AG gagne un onglet « Historique » construit sur ce endpoint, avec le même composant que l'historique des clés de répartition.

## 6. Cas limites

- AG supprimée alors qu'elle était encore en brouillon : `DELETE` tracé, la ligne reste.
- Vote modifié après dépouillement : refusé par le Pattern A (EP-018-S04) — l'audit enregistre les votes valides, pas les tentatives.
- PV remplacé par une version signée : `old_values.document_id` → `new_values.document_id`.
- Anonymisation d'un copropriétaire ayant voté : la ligne d'audit conserve `changed_by`, qui reste un uuid (ADR-009), et l'`unit_id` du vote, qui n'est pas une donnée personnelle.
- Séance rouverte puis reclôturée : deux lignes distinctes, horodatées.

## 7. Critères d'acceptation

- AC-1 : toute opération du tableau §2 produit exactement une ligne `audit_log` avec `changed_by` non nul quand elle vient d'un utilisateur.
- AC-2 : `old_values` / `new_values` ne contiennent que les champs effectivement modifiés.
- AC-3 : `save_attendance` enregistre l'état avant et après, pas seulement le nouveau.
- AC-4 : aucune ligne d'audit d'assemblée n'est routée vers `activity_log`.
- AC-5 : le test de routage épinglant le catalogue est mis à jour dans le même commit.

## 8. Plan de tests

Étendre les fichiers d'intégration existants des assemblées plutôt que d'en créer un : un cas par famille d'acte (convocation, présence, résolution, vote, PV), en appelant la couche `db` directement pour ne pas dépendre des préconditions métier du handler, plus un cas de bout en bout sur `POST /meetings/{id}/call` pour vérifier que l'acteur est bien transmis.

## 9. Ordre d'implémentation

1. Étendre `EntityType` / `Action` et la table de routage, avec le test d'exhaustivité.
2. Migrer les fonctions de l'assemblée, famille par famille, en compilant après chacune.
3. Mandats et procédures judiciaires.
4. Mettre à jour `ARCHITECTURE.md` (liste des entités auditées) et `EPICS.md` (statut de la story).
