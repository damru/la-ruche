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
      link: /technique
    - theme: alt
      text: Voir le code source
      link: https://github.com/damru/la-ruche

---

<div class="stats">
  <div class="stat"><b>13</b><span>modules livrés</span></div>
  <div class="stat"><b>v0.12</b><span>version courante</span></div>
  <div class="stat"><b>AGPL-3.0</b><span>ou licence commerciale</span></div>
</div>

<section id="parcours" class="section-reveal">
  <h2>Une année de copropriété, de bout en bout</h2>
  <p class="section-lede">
    Une copropriété, un syndic bénévole, un conseil syndical. Quatre étapes, telles
    qu'elles apparaissent dans l'application.
  </p>

  <div class="steps">

<article class="step">
      <h3><span class="step-num">1</span> Constituer le registre</h3>
      <ul>
        <li>Le syndic crée les lots et leur attribue une clé de répartition.</li>
        <li>L'application conserve chaque version des tantièmes avec ses dates de validité.</li>
        <li>Elle contrôle que la somme des clés atteint le total attendu.</li>
        <li>Tant que le total ne tombe pas juste, aucun appel de fonds n'est généré.</li>
      </ul>
</article>

<article class="step">
      <h3><span class="step-num">2</span> Inviter les copropriétaires</h3>
      <ul>
        <li>Chaque lot porte son propriétaire, son locataire éventuel et son état d'activation.</li>
        <li>Le syndic envoie une invitation par lien.</li>
        <li>Le résident crée lui-même son mot de passe.</li>
        <li>Le conseil syndical reçoit un rôle distinct du syndic.</li>
      </ul>
</article>

<article class="step">
      <h3><span class="step-num">3</span> Préparer l'assemblée</h3>
      <ul>
        <li>Le syndic rédige l'ordre du jour et les résolutions soumises au vote.</li>
        <li>L'application calcule la date limite de convocation à J−21.</li>
        <li>Elle contrôle que les pièces obligatoires sont jointes avant l'envoi.</li>
        <li>Elle fixe le délai de contestation à J+60 après la notification du PV.</li>
      </ul>
</article>

<article class="step">
      <h3><span class="step-num">4</span> Tenir le budget</h3>
      <ul>
        <li>Le syndic saisit le budget prévisionnel et ses lignes par clé.</li>
        <li>Chaque appel de fonds fige les tantièmes du moment dans un instantané.</li>
        <li>Une correction passe par un avoir, jamais par la modification de l'appel émis.</li>
        <li>L'application vérifie le taux du fonds de travaux avant chaque clôture.</li>
      </ul>
</article>

  </div>
</section>

<section id="fonctionnalites" class="section-reveal">
  <h2>Prêt à l'emploi, dès aujourd'hui</h2>
  <p class="section-lede">
    Treize modules déjà opérationnels : registre, assemblées, budget, documents, journal.
    Chaque module ci-dessous fonctionne aujourd'hui, et sa base légale est citée.
  </p>

  <div class="feature-cards">

<article class="card">
      <h3>Registre et clés de répartition</h3>
      <ul>
        <li>Lots, copropriétaires et tantièmes versionnés</li>
        <li>Clés de répartition multiples, dont une clé générale indestructible</li>
        <li>Historique conservé opposable après une mutation</li>
      </ul>
      <p class="legal"><a href="https://www.legifrance.gouv.fr/loda/id/JORFTEXT000000303999" target="_blank" rel="noopener">Art. 5, 10 et 14-1 de la loi du 10 juillet 1965</a></p>
</article>

<article class="card">
      <h3>Assemblées générales</h3>
      <ul>
        <li>Convocation, feuille de présence, quorum</li>
        <li>Résolutions et votes par majorité</li>
        <li>Procès-verbal signé, notifié, contestable</li>
      </ul>
      <p class="legal"><a href="https://www.legifrance.gouv.fr/loda/id/JORFTEXT000000303999" target="_blank" rel="noopener">Art. 24 à 26 de la loi de 1965</a> · <a href="https://www.legifrance.gouv.fr/loda/id/JORFTEXT000000303981" target="_blank" rel="noopener">art. 15, 17 et 18 du décret de 1967</a></p>
</article>

<article class="card">
      <h3>Budget et appels de fonds</h3>
      <ul>
        <li>Budget prévisionnel et rectificatifs approuvés en AG</li>
        <li>Appels de fonds avec instantané des tantièmes</li>
        <li>Avoirs et corrections sans réécriture de l'historique</li>
      </ul>
      <p class="legal"><a href="https://www.legifrance.gouv.fr/loda/id/JORFTEXT000000303999" target="_blank" rel="noopener">Art. 14-1 de la loi de 1965</a> · <a href="https://www.legifrance.gouv.fr/loda/id/JORFTEXT000000417546" target="_blank" rel="noopener">arrêté du 14 mars 2005</a></p>
</article>

<article class="card">
      <h3>Contrats et prestataires</h3>
      <ul>
        <li>Contrats, avenants et chaîne de remplacement</li>
        <li>Échéances de reconduction tacite et préavis</li>
        <li>Attestations d'assurance rattachées</li>
      </ul>
      <p class="legal"><a href="https://www.legifrance.gouv.fr/loda/id/JORFTEXT000000303999" target="_blank" rel="noopener">Art. 18 de la loi de 1965</a></p>
</article>

<article class="card">
      <h3>Tâches et signalements</h3>
      <ul>
        <li>Signalement converti en tâche, avec frise commune</li>
        <li>Lien prestataire par jeton, limité à l'intervention</li>
        <li>Sinistres déclarés dans les délais</li>
      </ul>
      <p class="legal"><a href="https://www.legifrance.gouv.fr/codes/section_lc/LEGITEXT000006073984/LEGISCTA000006165582" target="_blank" rel="noopener">Code des assurances</a> pour les délais de déclaration</p>
</article>

<article class="card">
      <h3>Carnet d'entretien</h3>
      <ul>
        <li>Registre alimenté à la clôture des interventions</li>
        <li>Corrections ajoutées, jamais réécrites</li>
        <li>Export PDF signé</li>
      </ul>
      <p class="legal"><a href="https://www.legifrance.gouv.fr/loda/id/JORFTEXT000000584714" target="_blank" rel="noopener">Décret n° 2001-477 du 30 mai 2001</a></p>
</article>

<article class="card">
      <h3>Documents</h3>
      <ul>
        <li>Dépôt, versions et catégories réglementaires</li>
        <li>Suppression différée selon la durée de conservation</li>
        <li>Accès limité par rôle</li>
      </ul>
      <p class="legal"><a href="https://www.legifrance.gouv.fr/loda/id/JORFTEXT000000303999" target="_blank" rel="noopener">Art. 18-I-5 de la loi de 1965 (loi ALUR)</a></p>
</article>

<article class="card">
      <h3>Journal d'activité</h3>
      <ul>
        <li>Piste probante comptable, consultation de dix ans</li>
        <li>Frise de cycle de vie pour les résidents</li>
        <li>Une seule capture d'événement, deux projections</li>
      </ul>
      <p class="legal"><a href="https://www.legifrance.gouv.fr/loda/id/JORFTEXT000000303999" target="_blank" rel="noopener">Art. 18 de la loi de 1965</a> · <a href="https://www.legifrance.gouv.fr/jorf/article_jo/JORFARTI000033220265" target="_blank" rel="noopener">RGPD</a> pour l'anonymisation</p>
</article>

<article class="card">
      <h3>Consultations &amp; sondages</h3>
      <ul>
        <li>Consultations du conseil syndical ouvertes par le syndic</li>
        <li>Vote en ligne des résidents, une réponse par utilisateur</li>
        <li>Résultats en temps réel, explicitement non décisionnels</li>
      </ul>
</article>

<article class="card">
      <h3>Calendrier</h3>
      <ul>
        <li>Vue mensuelle et agenda des événements de la copropriété</li>
        <li>Filtres par type et par période</li>
        <li>Export ICS pour les agendas personnels</li>
      </ul>
</article>

  </div>

  <h2>La suite, en route</h2>
  <p class="section-lede">
    La comptabilité légale complète, le recouvrement et les états datés sont déjà dans les
    tuyaux. Une fonctionnalité n'entre dans cette liste que le jour où elle est livrée :
    rien n'est promis en l'air.
  </p>

  <div class="feature-cards">

<article class="card card-planned">
      <h3>Documents comptables légaux</h3>
      <ul>
        <li>Annexes I, II et III du décret de 1967</li>
        <li>Exports au plan comptable de l'arrêté de 2005</li>
      </ul>
      <p class="legal"><a href="https://www.legifrance.gouv.fr/loda/id/JORFTEXT000000303981" target="_blank" rel="noopener">Décret du 17 mars 1967</a> · <a href="https://www.legifrance.gouv.fr/loda/id/JORFTEXT000000417546" target="_blank" rel="noopener">arrêté du 14 mars 2005</a></p>
</article>

<article class="card card-planned">
      <h3>Déclaration RNC et fiche synthétique</h3>
      <ul>
        <li>Dossier de déclaration annuelle prêt au dépôt</li>
        <li>Fiche synthétique publiée aux copropriétaires</li>
      </ul>
      <p class="legal"><a href="https://www.legifrance.gouv.fr/loda/id/JORFTEXT000000303999" target="_blank" rel="noopener">Loi ALUR</a> · <a href="https://www.legifrance.gouv.fr/loda/id/JORFTEXT000000303999" target="_blank" rel="noopener">art. 8-2 de la loi de 1965</a></p>
</article>

<article class="card card-planned">
      <h3>Recouvrement des impayés</h3>
      <ul>
        <li>Identification des lots en solde débiteur</li>
        <li>Relances et mise en demeure imprimable</li>
      </ul>
      <p class="legal"><a href="https://www.legifrance.gouv.fr/loda/id/JORFTEXT000000303999" target="_blank" rel="noopener">Art. 19-2 de la loi de 1965</a></p>
</article>

<article class="card card-planned">
      <h3>Export RGPD du copropriétaire</h3>
      <ul>
        <li>Dossier des données personnelles et de la traçabilité</li>
        <li>Horodatage de la demande</li>
      </ul>
      <p class="legal"><a href="https://www.legifrance.gouv.fr/jorf/article_jo/JORFARTI000033220263" target="_blank" rel="noopener">RGPD, art. 15 (droit d'accès)</a></p>
</article>

<article class="card card-planned">
      <h3>États datés complets</h3>
      <ul>
        <li>Dossier documentaire assemblé en un PDF unique</li>
        <li>Dette fournisseurs calculée depuis les contrats</li>
      </ul>
      <p class="legal"><a href="https://www.legifrance.gouv.fr/codes/article_lc/LEGIARTI000031839612" target="_blank" rel="noopener">Art. L721-2 du code de la construction et de l'habitation</a></p>
</article>

<article class="card card-planned">
      <h3>Visualisation PDF intégrée</h3>
      <ul>
        <li>Procès-verbaux et relances consultables sans téléchargement</li>
        <li>Accès contrôlé par rôle</li>
      </ul>
</article>

  </div>
</section>

<section id="roles" class="section-reveal">
  <h2>Un accès par rôle</h2>
  <p class="section-lede">
    Chaque acteur de la copropriété voit l'application à sa mesure.
  </p>
  <div class="feature-cards">
    <article class="card">
      <h3>Syndic</h3>
      <ul>
        <li>Accès complet à la gestion</li>
      </ul>
    </article>
    <article class="card">
      <h3>Conseil syndical</h3>
      <ul>
        <li>Accès élargi, sans la gestion du budget</li>
      </ul>
    </article>
    <article class="card">
      <h3>Copropriétaire et locataire</h3>
      <ul>
        <li>Accès à leurs lots et aux documents partagés</li>
      </ul>
    </article>
    <article class="card">
      <h3>Prestataire</h3>
      <ul>
        <li>Accès par jeton, limité à l'intervention concernée</li>
      </ul>
    </article>
  </div>
</section>

<section id="captures" class="section-reveal">
  <h2>Captures</h2>
  <p class="section-lede">
    Les captures viennent de la démo embarquée : la copropriété fictive de démonstration,
    telle qu'elle se présente à l'installation, bandeau de démonstration compris. Elles sont
    régénérées par la CI à chaque changement visuel, clair et sombre, ordinateur et mobile.
    Cliquez sur une capture pour l'afficher en grand, et basculez le thème en haut à droite
    pour voir la version sombre.
  </p>

  <div class="shot-grid">

  <figure>

  ![Tableau de bord](/screenshots/dashboard--1440--light.webp#light)![Tableau de bord](/screenshots/dashboard--1440--dark.webp#dark)

  <figcaption>Tableau de bord de la résidence</figcaption>

  </figure>

  <figure>

  ![Registre de la copropriété](/screenshots/registry--1440--light.webp#light)![Registre de la copropriété](/screenshots/registry--1440--dark.webp#dark)

  <figcaption>Registre et clés de répartition</figcaption>

  </figure>

  <figure>

  ![Résidents et lots](/screenshots/residents--1440--light.webp#light)![Résidents et lots](/screenshots/residents--1440--dark.webp#dark)

  <figcaption>Résidents et lots</figcaption>

  </figure>

  <figure>

  ![Assemblées générales](/screenshots/meetings--1440--light.webp#light)![Assemblées générales](/screenshots/meetings--1440--dark.webp#dark)

  <figcaption>Assemblées générales</figcaption>

  </figure>

  <figure>

  ![Budget prévisionnel](/screenshots/budget--1440--light.webp#light)![Budget prévisionnel](/screenshots/budget--1440--dark.webp#dark)

  <figcaption>Budget et appels de fonds</figcaption>

  </figure>

  <figure>

  ![Contrats](/screenshots/contracts--1440--light.webp#light)![Contrats](/screenshots/contracts--1440--dark.webp#dark)

  <figcaption>Contrats et prestataires</figcaption>

  </figure>

  <figure>

  ![Documents](/screenshots/documents--1440--light.webp#light)![Documents](/screenshots/documents--1440--dark.webp#dark)

  <figcaption>Documents</figcaption>

  </figure>

  <figure>

  ![Carnet d'entretien](/screenshots/logbook--1440--light.webp#light)![Carnet d'entretien](/screenshots/logbook--1440--dark.webp#dark)

  <figcaption>Carnet d'entretien</figcaption>

  </figure>

  <figure>

  ![Tâches et signalements](/screenshots/tasks--1440--light.webp#light)![Tâches et signalements](/screenshots/tasks--1440--dark.webp#dark)

  <figcaption>Tâches et signalements</figcaption>

  </figure>

  </div>

  <h3>Sur mobile</h3>
  <p class="section-lede">
    L'interface s'adapte à l'écran du téléphone : pendant l'assemblée, chaque
    copropriétaire suit les résolutions depuis son mobile.
  </p>

  <div class="shot-grid shot-grid-mobile">

  <figure>

  ![Registre, vue mobile](/screenshots/registry--375--light.webp#light)![Registre, vue mobile](/screenshots/registry--375--dark.webp#dark)

  <figcaption>Registre, vue mobile</figcaption>

  </figure>

  <figure>

  ![Résidents, vue mobile](/screenshots/residents--375--light.webp#light)![Résidents, vue mobile](/screenshots/residents--375--dark.webp#dark)

  <figcaption>Résidents, vue mobile</figcaption>

  </figure>

  <figure>

  ![Assemblées, vue mobile](/screenshots/meetings--375--light.webp#light)![Assemblées, vue mobile](/screenshots/meetings--375--dark.webp#dark)

  <figcaption>Assemblées, vue mobile</figcaption>

  </figure>

  <figure>

  ![Budget, vue mobile](/screenshots/budget--375--light.webp#light)![Budget, vue mobile](/screenshots/budget--375--dark.webp#dark)

  <figcaption>Budget, vue mobile</figcaption>

  </figure>

  </div>
</section>

<section id="legal" class="section-reveal">
  <h2>Licence &amp; conformité</h2>
  <p class="section-lede">
    Le logiciel est publié sous AGPL-3.0, avec une licence commerciale pour les usages
    qui ne peuvent pas supporter l'obligation de publication.
  </p>
  <div class="legal-list">
<div><b>AGPL-3.0</b><span>Code source disponible, modifications partagées si le service est exposé.</span></div>
<div><b>Licence commerciale</b><span>Pour les structures qui ne peuvent pas publier leurs modifications.</span></div>
<div><b>RGPD</b><span>Anonymisation sur demande, conservation comptable de dix ans préservée.</span></div>
<div><b>Loi de 1965</b><span>Majorités, délais de convocation et de contestation calculés par l'application.</span></div>
  </div>
</section>

<div class="home-next">

[Voir le code source sur GitHub](https://github.com/damru/la-ruche){.btn-brand}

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
.section-lede {
  color: var(--color-on-surface-variant);
  font-size: 17px;
}
.steps {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(300px, 1fr));
  gap: 20px;
  margin: 24px 0;
}
.step {
  background: var(--color-surface);
  border: 1px solid var(--color-outline-variant);
  border-radius: 16px;
  padding: 20px 24px;
}
.step h3 {
  display: flex;
  align-items: center;
  gap: 10px;
  margin-top: 0;
}
.step-num {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 28px;
  height: 28px;
  border-radius: 9999px;
  background: var(--color-primary-tint);
  color: var(--color-primary);
  font-family: var(--font-mono);
  font-size: 15px;
}
.legal-list div {
  display: flex;
  gap: 16px;
  padding: 12px 0;
  border-top: 1px solid var(--color-outline-variant);
}
.legal-list b {
  min-width: 180px;
}
.legal-list span {
  color: var(--color-on-surface-variant);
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
  color: var(--color-on-primary) !important;
  font-weight: 500;
}
.btn-brand:hover {
  text-decoration: none;
  background: color-mix(in oklch, var(--color-primary) 88%, black);
}
</style>
