# Spécification technique — EP-021-S04

**Story :** Auditer les actions sur les comptes et l'exercice des droits RGPD — création, désactivation, réactivation d'un résident, changement de rôles, invitation et acceptation d'invitation, anonymisation : chacune écrit une ligne `audit_log`.

**État :** NON IMPLÉMENTÉ
**Épic :** EP-021 — Conformité différée : RGPD, courriers automatiques & audit log
**Réf. :** [LEGAL.md](../LEGAL.md) §8 (RGPD, droit d'effacement) | [PRD - Profil et préférences.md](../product/PRD%20-%20Profil%20et%20pr%C3%A9f%C3%A9rences.md) | ADR-009, ADR-013
**Stories liées :** EP-002-S05 (anonymisation livrée), EP-021-S01 (export du droit d'accès), EP-018-S08 (module `domain/journal`)

---

## 1. Quoi

Les opérations qui touchent aux **droits d'accès** et aux **données personnelles** ne laissent aucune trace aujourd'hui :

- `PUT /users/{id}/roles` change les droits d'un compte — un passage en `manager` donne accès aux données comptables de toute la copropriété ;
- `DELETE /users/{id}` (désactivation), `POST /users/{id}/reactivate` font entrer et sortir un résident ;
- `POST /users/{id}/anonymize` exécute le droit à l'effacement : la copropriété doit pouvoir **prouver** qu'elle l'a exécuté, et quand ;
- `POST /users/invite`, `DELETE /users/invites/{id}`, `POST /auth/invite/accept` : l'acceptation rattache un résident à l'immeuble et peut transférer la propriété de lots.

C'est une exigence de conformité, pas de confort : sans trace, ni l'audit interne ni un contrôle externe ne peuvent établir qui a élevé les privilèges ni qu'une demande d'effacement a été traitée.

## 2. État actuel du code

| Opération | Fonction | Tracé |
|---|---|---|
| Créer un résident | `db::user::create_resident`, `create_user_building` | non |
| Modifier un résident | `db::user::update_resident` | non |
| Désactiver / réactiver | `db::user::{archive_user,reactivate_user}` | non |
| Changer les rôles | `db::user::update_roles` | non |
| Anonymiser (RGPD) | `db::user::anonymize_user` | non |
| Inviter / révoquer / renvoyer une invitation | `db::user::{create_invite_token,revoke_invite_by_id,create_invite_for_existing_user}` | non |
| Accepter une invitation | `db::user::{consume_invite_token,create,create_user_building}` + `db::unit::transfer_ownership` | non |

Les sessions (`save_refresh_token`, `rotate_refresh_token`) et le mot de passe (`create_token`, `update_password`) restent hors périmètre : ils relèvent du journal technique, pas de la piste probante.

## 3. Modèle de données

Aucune table nouvelle. Extension du catalogue :

- `EntityType` : `UserAccount` (et `Invitation` si l'on veut suivre le cycle d'invitation distinctement) ;
- `Action` : `Invite`, `Accept`, `Anonymize`, `Deactivate`, `Reactivate`, `RoleChange` — vocabulaire probant en majuscules ;
- routage vers `AuditSink` uniquement.

Contrainte propre à cette story : une ligne d'audit ne doit **jamais** réintroduire de donnée personnelle après anonymisation. `audit_log.changed_by` conserve l'uuid (ADR-009), `entity_id` aussi ; aucun nom, email ou téléphone dans `old_values` / `new_values` pour `Anonymize`.

## 4. Backend

Chaque fonction passe en transaction et émet avant le commit, avec `Some(auth.user_id)` transmis depuis le handler. Points de vigilance :

- **`update_roles`** écrit l'ancien et le nouvel ensemble de rôles : c'est la seule preuve d'une élévation de privilège ;
- **`anonymize_user`** écrit une ligne dont le payload se limite à un booléen d'effacement et à la liste des champs neutralisés — jamais leur contenu ;
- **`invite_accept`** enchaîne plusieurs écritures (compte, rattachement, transfert de lots) : une seule ligne d'audit agrégée par invitation acceptée, avec les identifiants de lots transférés, plutôt qu'une ligne par table ;
- un compte déjà anonymisé ne peut plus être réactivé : le refus intervient avant l'audit.

## 5. Frontend

Aucun écran nouveau. L'historique d'un compte s'affiche via `GET /audit` (EP-021-S03), filtré sur `entity_type = user_account`.

## 6. Cas limites

- Anonymisation d'un utilisateur qui a des lignes d'audit antérieures : elles restent, `changed_by` reste un uuid.
- Auto-modification de ses propres rôles : refusée par les gardes existants, donc pas d'audit.
- Invitation acceptée puis compte désactivé : trois lignes distinctes (invitation, acceptation, désactivation).
- Transfert de propriété à l'acceptation : la ligne porte les `unit_id`, pas les noms des deux parties.

## 7. Critères d'acceptation

- AC-1 : toute opération du tableau §2 écrit une ligne `audit_log` avec `changed_by` renseigné.
- AC-2 : `RoleChange` porte `old_values.roles` et `new_values.roles`.
- AC-3 : `Anonymize` ne contient aucune donnée personnelle dans son payload.
- AC-4 : la suppression d'un compte n'efface aucune ligne d'audit antérieure (aucune cascade vers `audit_log`).
- AC-5 : test de routage et `ARCHITECTURE.md` mis à jour dans le même commit.

## 8. Plan de tests

Étendre le fichier d'intégration existant des comptes avec un cas par action sensible (`update_roles`, `anonymize`, `archive_user`, `invite_accept`), et un cas dédié qui assure qu'après anonymisation aucune ligne d'audit ne contient d'email ni de nom. Un test RGPD négatif est aussi utile que les positifs : il attrape la fuite de données dans le payload.

## 9. Ordre d'implémentation

1. Catalogue `EntityType` / `Action` + routage.
2. Rôles et cycle de vie du compte (création, désactivation, réactivation).
3. Anonymisation, avec le test de non-régression sur les données personnelles.
4. Invitations et acceptation (écriture agrégée).
5. Mise à jour de `ARCHITECTURE.md` et du statut dans `EPICS.md`.
