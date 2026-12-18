---
layout: home

hero:
  name: La Ruche
  text: La copropriété, sans le syndic professionnel.
  tagline: >
    Application web open source de gestion de copropriété participative, pour les syndics
    bénévoles et les conseils syndicaux. Registre, assemblées, budget, appels de fonds et
    documents, avec la trace de chaque décision. L'interface s'adapte au téléphone :
    pendant l'assemblée, chaque copropriétaire suit les résolutions depuis son mobile.
  actions:
    - theme: brand
      text: Installer la démo
      link: /installation
    - theme: alt
      text: Voir le code source
      link: https://github.com/damru/la-ruche

features:
  - title: Registre et clés de répartition
    details: >
      Lots, copropriétaires et tantièmes versionnés. Clés de répartition multiples, dont une
      clé générale indestructible. Historique conservé, opposable après une mutation.
  - title: Assemblées générales
    details: >
      Convocation, feuille de présence, quorum. Résolutions et votes par majorité.
      Procès-verbal signé, notifié, contestable.
  - title: Budget et appels de fonds
    details: >
      Budget prévisionnel et rectificatifs approuvés en AG. Appels de fonds avec instantané
      des tantièmes. Avoirs et corrections sans réécriture de l'historique.
  - title: Contrats et prestataires
    details: >
      Contrats, avenants et chaîne de remplacement. Échéances de reconduction tacite et
      préavis. Attestations d'assurance rattachées.
  - title: Documents
    details: >
      Dépôt, versions et catégories réglementaires. Suppression différée selon la durée de
      conservation. Accès limité par rôle.
  - title: Journal d'activité
    details: >
      Piste probante comptable, consultation de dix ans. Frise de cycle de vie pour les
      résidents. Une seule capture d'événement, deux projections.
---

<div class="stats">
  <div class="stat"><b>13</b><span>modules livrés</span></div>
  <div class="stat"><b>v0.12</b><span>version courante</span></div>
  <div class="stat"><b>AGPL-3.0</b><span>ou licence commerciale</span></div>
</div>

## Une année de copropriété, de bout en bout

Une copropriété, un syndic bénévole, un conseil syndical. Quatre étapes, telles
qu'elles apparaissent dans l'application.

### 1. Constituer le registre

- Le syndic crée les lots et leur attribue une clé de répartition.
- L'application conserve chaque version des tantièmes avec ses dates de validité.
- Elle contrôle que la somme des clés atteint le total attendu.
- Tant que le total ne tombe pas juste, aucun appel de fonds n'est généré.

### 2. Inviter les copropriétaires

- Chaque lot porte son propriétaire, son locataire éventuel et son état d'activation.
- Le syndic envoie une invitation par lien.
- Le résident crée lui-même son mot de passe.
- Le conseil syndical reçoit un rôle distinct du syndic.

### 3. Préparer l'assemblée

- Le syndic rédige l'ordre du jour et les résolutions soumises au vote.
- L'application calcule la date limite de convocation à J−21.
- Elle contrôle que les pièces obligatoires sont jointes avant l'envoi.
- Elle fixe le délai de contestation à J+60 après la notification du PV.

### 4. Tenir le budget

- Le syndic saisit le budget prévisionnel et ses lignes par clé.
- Chaque appel de fonds fige les tantièmes du moment dans un instantané.
- Une correction passe par un avoir, jamais par la modification de l'appel émis.
- L'application vérifie le taux du fonds de travaux avant chaque clôture.

<div class="home-next">
  <a class="btn-brand" href="/fonctionnalites">Voir les treize modules livrés</a>
</div>

<style>
.stats {
  display: flex;
  gap: 32px;
  justify-content: center;
  margin: 48px auto 0;
  flex-wrap: wrap;
}
.stat {
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 4px;
}
.stat b {
  font-family: var(--font-mono);
  font-size: 28px;
  color: var(--color-primary);
}
.stat span {
  color: var(--color-on-surface-variant);
  font-size: 14px;
}
.home-next {
  text-align: center;
  margin: 48px 0 24px;
}
.btn-brand {
  display: inline-block;
  padding: 10px 24px;
  border-radius: 9999px;
  background: var(--color-primary);
  color: var(--color-on-primary);
  font-weight: 500;
}
</style>
