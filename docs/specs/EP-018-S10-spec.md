# Spécification technique — EP-018-S10

**Story :** Auditer les actes juridiques courants — création, modification et suppression des contrats fournisseurs, des sinistres, des entrées du carnet d'entretien et du registre de la copropriété (immeuble, lots, références EDD, états datés) écrivent une ligne `audit_log`.

**État :** PARTIEL — `(vendor_contract, UPDATE)` est audité depuis EP-018-S08, tout le reste ne l'est pas
**Épic :** EP-018 — Immutabilité comptable & auditabilité probante
**Réf. :** [LEGAL.md](../LEGAL.md) §1.4 (carnet), §1.2 (EDD), §4.7 (état daté) | [PRD - Registre de la copropriété.md](../product/PRD%20-%20Registre%20de%20la%20copropri%C3%A9t%C3%A9.md) | ADR-008, ADR-009, ADR-013
**Stories liées :** EP-018-S08 (module `domain/journal`), EP-021-S03 (endpoint `GET /audit`)

---

## 1. Quoi

Quatre familles d'actes juridiques sont modifiables depuis l'application sans laisser de trace :

- **les contrats fournisseurs** : création, résiliation (`terminate` implique une date de fin, donc un engagement), suppression, acquittement d'une échéance. Seule la modification simple est auditée aujourd'hui ;
- **les sinistres** : déclaration à l'assureur, modification, suppression — la déclaration fait courir un délai légal ;
- **le carnet d'entretien** : c'est un registre réglementaire (décret n° 2001-477). Les corrections y sont déjà append-only (EP-018-S07), mais créer, modifier ou supprimer une entrée ne laisse aucune trace ;
- **le registre de la copropriété** : nom, adresse et `shares_total` de l'immeuble (ce dernier entre dans le calcul des appels de fonds), création / modification / archivage d'un lot, dépôt d'une référence EDD, création et génération d'un état daté.

## 2. État actuel du code

| Famille | Opérations | Fonction | Tracé |
|---|---|---|---|
| Contrats | créer, résilier, supprimer, acquitter une échéance | `db::contract::{create,terminate,delete,acknowledge_reminder}` | non |
| Contrats | modifier | `db::contract::update` | oui (`UPDATE`) |
| Sinistres | créer, modifier, supprimer, déclarer | `db::claim::{create,update,delete,declare}` | non |
| Carnet | créer, modifier, supprimer | `db::maintenance_log::{create,update,delete}` | non |
| Carnet | correction | `db::maintenance_log::create_correction` | append-only (pas d'audit, par choix) |
| Immeuble | modifier | `db::building::update` | non |
| Lots | créer, modifier, archiver | `db::unit::{create,update,archive}` | non |
| EDD | déposer une référence | `db::edd_reference::create` | non |
| État daté | créer une demande, figer le snapshot | `db::etat_date::{create_request,store_snapshot}` | non |

Le transfert de propriété d'un lot est hors de cette story : EP-021-S03 le liste déjà dans son câblage exhaustif.

## 3. Modèle de données

Aucune table nouvelle. Extension du catalogue `domain::journal` :

- `EntityType` : `Claim`, `MaintenanceLog`, `Building`, `Unit`, `EddReference`, `EtatDate` ;
- `Action` : `Declare` (déclaration de sinistre) en plus de `Create` / `Update` / `Delete` ;
- routage vers `AuditSink` uniquement.

`ARCHITECTURE.md` porte la liste des entités auditées : elle est mise à jour dans le même commit.

## 4. Backend

Chaque fonction passe en transaction et émet avant le commit. Points de vigilance :

- **`shares_total` de l'immeuble** conditionne la répartition des charges : la ligne d'audit porte l'ancienne et la nouvelle valeur, sinon une variation de tantième globaux serait indétectable ;
- **l'archivage d'un lot** (`archive`) n'est pas une suppression : `new_values.archived_at` renseigné, `deleted_at` nul ;
- **`store_snapshot` d'un état daté** fige des montants : l'audit porte l'empreinte des montants figés, pas le document entier ;
- **suppression d'un sinistre** : les pièces jointes et notes suivent (`ON DELETE CASCADE`) ; la ligne d'audit garde l'identifiant, le motif si fourni, et rien d'autre ;
- **carnet** : ne pas dupliquer la logique de correction déjà append-only — `create_correction` reste sans audit, la correction étant elle-même une ligne consultable.

## 5. Frontend

Aucun écran nouveau : l'historique est servi par `GET /audit` (EP-021-S03). Les vues de détail (contrat, sinistre, carnet, lot) gagnent un accès à l'historique de l'entité une fois l'endpoint disponible.

## 6. Cas limites

- Contrat résilié puis rouvert par avenant : deux lignes (`UPDATE` de l'ancien, `CREATE` du nouveau, chaîne `predecessor_id`).
- Lot archivable uniquement sans appel de fonds en cours : le refus reste un refus, aucune ligne n'est écrite.
- `building::update` sur un champ non modifiable (`shares_total` figé après premier appel émis) : refus, pas d'audit.
- Anonymisation d'un copropriétaire propriétaire d'un lot : la ligne d'audit du lot conserve `changed_by` (uuid), jamais le nom.

## 7. Critères d'acceptation

- AC-1 : chaque opération du tableau §2 produit exactement une ligne `audit_log`.
- AC-2 : les suppressions écrivent `old_values`, jamais `new_values`.
- AC-3 : `building::update` écrit l'ancien et le nouveau `shares_total` quand il change.
- AC-4 : aucun de ces couples n'est routé vers `activity_log`.
- AC-5 : le test de routage et `ARCHITECTURE.md` sont mis à jour dans le même commit.

## 8. Plan de tests

Étendre les fichiers d'intégration existants par domaine (contrats, sinistres, carnet, registre) avec un cas par famille, en appelant la couche `db` et en vérifiant `entity_type`, `operation`, `old_values` / `new_values`. Un seul cas de bout en bout (`DELETE /contracts/{id}`) pour vérifier la transmission de l'acteur depuis le handler.

## 9. Ordre d'implémentation

1. Catalogue `EntityType` / `Action` + routage + test d'exhaustivité.
2. Contrats, puis sinistres.
3. Carnet et registre (immeuble, lots, EDD, état daté).
4. Mise à jour de `ARCHITECTURE.md` et du statut dans `EPICS.md`.
