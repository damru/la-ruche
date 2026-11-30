# Spécification technique — EP-017-S07

**Story :** Compléter la frise — émettre un événement `activity_log` pour les mutations secondaires de signalement et de tâche qui n'en produisent aucun aujourd'hui.

**État :** IMPLÉMENTÉ (backend + frontend)
**Épic :** EP-017 — Journal d'activité & Suivi de cycle de vie
**Réf. :** [PRD - Journal d'activité.md](../product/PRD%20-%20Journal%20d%27activit%C3%A9.md) | ADR-013
**Stories liées :** EP-017-S02 (onze événements livrés), EP-017-S03 (endpoints timeline), EP-017-S06 (visibilité par rôle)

---

## 1. Quoi

EP-017-S02 a instrumenté onze points de mutation : côté tâche la création, le changement de statut, le changement d'assignataire, l'attribution d'un prestataire, la génération du lien vendeur, la soumission du prestataire et la clôture ; côté signalement la création, le changement de statut, l'ajout de photo et la conversion.

Six mutations visibles par l'utilisateur n'émettent rien. La conséquence est concrète : un résident modifie son signalement, la timeline ne le montre pas ; un gestionnaire ajoute un commentaire, il n'apparaît pas dans l'historique ; une tâche est supprimée, la frise garde les événements d'une entité qui n'existe plus sans dire qu'elle a été supprimée.

| Mutation | Fonction | Effet sur la frise |
|---|---|---|
| Modifier un signalement | `db::report::update` | l'état change sans trace |
| Supprimer un signalement | `db::report::delete` | la frise s'arrête sans épilogue |
| Ajouter un commentaire | `db::report::add_comment` | contribution invisible |
| Détacher une pièce jointe | `db::report::detach_document` | pièce disparue sans trace |
| Supprimer une tâche | `db::task::delete` | idem signalement |
| Révoquer le lien prestataire | `db::task::revoke_token` | la tâche revient en ouvert sans explication |

## 2. État actuel du code

`domain::journal` route déjà `(report, …)` et `(task, …)` vers `ActivitySink` ; il suffit d'ajouter les actions au catalogue et d'émettre aux six sites. Aucune table ni colonne nouvelle.

## 3. Modèle de données

`activity_log` est inchangée. Extension du catalogue :

- `Action` : `Updated`, `Deleted`, `CommentAdded`, `DocumentDetached`, `LinkRevoked` (forme snake_case de la frise) ;
- routes : toutes vers `ActivitySink` uniquement.

## 4. Backend

Chaque site passe dans la transaction de sa mutation et émet avant le commit. Points de vigilance :

- **suppression** : l'événement porte `new_values` nul et un `payload` réduit (`{ "deleted": true }`) — la frise doit survivre à la disparition de l'entité, donc aucun payload ne doit dépendre d'une jointure ultérieure ;
- **commentaire** : ne pas recopier le texte du commentaire dans le payload, seulement son identifiant et son auteur — le commentaire est déjà stocké et anonymisable ;
- **révocation du lien** : l'action doit être lisible par le résident (« lien prestataire révoqué »), pas la formulation technique du jeton ;
- **modification** : payload avant/après limité aux champs modifiés, comme pour les tâches.

## 5. Frontend

Aucune vue nouvelle : `CTimelineList` affiche déjà les actions du catalogue. Ajouter les libellés i18n des cinq nouvelles actions et leur icône dans `ACTION_STYLES`, avec le même fallback que les actions existantes.

## 6. Cas limites

- Suppression d'un signalement déjà converti en tâche : la frise de la tâche reste, celle du signalement reçoit l'événement de suppression.
- Commentaire anonyme (signalement anonyme) : l'événement ne doit pas exposer l'identité de l'auteur, la règle existante de masquage s'applique après filtrage.
- Détachement d'une pièce qui n'existe plus : refus avant émission, pas d'événement fantôme.
- Action nouvelle non connue du frontend : le fallback `unknown` existant s'applique, aucun écran cassé.

## 7. Critères d'acceptation

- AC-1 : les six mutations produisent exactement un événement chacune.
- AC-2 : les événements de suppression restent lisibles après la disparition de l'entité.
- AC-3 : aucun payload ne contient de texte de commentaire ni de nom de personne.
- AC-4 : les nouvelles actions respectent les règles de visibilité d'EP-017-S06.
- AC-5 : test de routage et libellés i18n livrés dans le même commit.

## 8. Plan de tests

Étendre les fichiers d'intégration existants de la frise avec un cas par mutation (émission, action attendue, payload), plus un cas de bout en bout sur l'ajout de commentaire pour vérifier l'apparition dans `GET /reports/{id}/timeline`.

## 9. Ordre d'implémentation

1. Catalogue `Action` + routes + test d'exhaustivité.
2. Signalement (modification, suppression, commentaire, détachement).
3. Tâche (suppression, révocation du lien).
4. Libellés i18n et icônes, puis mise à jour du statut dans `EPICS.md`.
