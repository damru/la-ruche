# Captures

Les captures ci-dessous viennent de la démo embarquée : la copropriété fictive
de démonstration, telle qu'elle se présente à l'installation, bandeau de
démonstration compris. Elles sont régénérées par la CI à chaque changement
visuel, clair et sombre, ordinateur et mobile. Basculez le thème en haut à
droite pour voir la version sombre.

Elles sont recadrées à une fenêtre d'écran et converties en WebP par
`npm --prefix site run captures`, depuis les basiques Playwright du dépôt.

## Sur ordinateur

<div class="shot-grid">

![Tableau de bord](/screenshots/dashboard--1440--light.webp#light)![Tableau de bord](/screenshots/dashboard--1440--dark.webp#dark)

![Registre de la copropriété](/screenshots/registry--1440--light.webp#light)![Registre de la copropriété](/screenshots/registry--1440--dark.webp#dark)

![Résidents et lots](/screenshots/residents--1440--light.webp#light)![Résidents et lots](/screenshots/residents--1440--dark.webp#dark)

![Assemblées générales](/screenshots/meetings--1440--light.webp#light)![Assemblées générales](/screenshots/meetings--1440--dark.webp#dark)

![Budget prévisionnel](/screenshots/budget--1440--light.webp#light)![Budget prévisionnel](/screenshots/budget--1440--dark.webp#dark)

![Contrats](/screenshots/contracts--1440--light.webp#light)![Contrats](/screenshots/contracts--1440--dark.webp#dark)

![Documents](/screenshots/documents--1440--light.webp#light)![Documents](/screenshots/documents--1440--dark.webp#dark)

![Carnet d'entretien](/screenshots/logbook--1440--light.webp#light)![Carnet d'entretien](/screenshots/logbook--1440--dark.webp#dark)

![Tâches et signalements](/screenshots/tasks--1440--light.webp#light)![Tâches et signalements](/screenshots/tasks--1440--dark.webp#dark)

</div>

## Sur mobile

L'interface s'adapte à l'écran du téléphone : pendant l'assemblée, chaque
copropriétaire suit les résolutions depuis son mobile.

<div class="shot-grid shot-grid-mobile">

![Registre, vue mobile](/screenshots/registry--375--light.webp#light)![Registre, vue mobile](/screenshots/registry--375--dark.webp#dark)

![Résidents, vue mobile](/screenshots/residents--375--light.webp#light)![Résidents, vue mobile](/screenshots/residents--375--dark.webp#dark)

![Assemblées, vue mobile](/screenshots/meetings--375--light.webp#light)![Assemblées, vue mobile](/screenshots/meetings--375--dark.webp#dark)

![Budget, vue mobile](/screenshots/budget--375--light.webp#light)![Budget, vue mobile](/screenshots/budget--375--dark.webp#dark)

</div>

<style>
.shot-grid {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(380px, 1fr));
  gap: 20px;
  margin: 24px 0;
}
.shot-grid img {
  width: 100%;
  border-radius: 12px;
  border: 1px solid var(--color-outline-variant);
}
.shot-grid-mobile {
  grid-template-columns: repeat(auto-fill, minmax(200px, 1fr));
}
</style>
