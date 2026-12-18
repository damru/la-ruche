# Installer la démo

Une copropriété fictive, dix comptes, des données de bout en bout.
Docker Compose, deux commandes.

```bash
git clone https://github.com/damru/la-ruche && cd la-ruche
make setup   # base de données, secrets, seeds
make dev     # backend sur :8080, frontend sur :5173
```

Comptes de démonstration dans `docs/DEV_ACCOUNTS.md`. Mot de passe commun
`Demo1234!`. Syndic : `alice.martin@laruche.test`.
