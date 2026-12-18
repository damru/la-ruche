# Doc technique

Tout ce qu'il faut pour faire tourner La Ruche soi-même. Le détail complet
vit dans le dépôt : cette page présente et pointe.

## Stack

Backend Rust (Axum, SQLx) sur PostgreSQL 16, frontend Vue 3 + TypeScript +
Tailwind v4, stockage objet RustFS, reverse-proxy Caddy, conteneurs Docker
Compose. Détails : [docs/ARCHITECTURE.md](https://github.com/damru/la-ruche/blob/main/docs/ARCHITECTURE.md).

## Démarrage rapide (développement)

```bash
make setup      # base de données, secrets, seeds
make dev        # backend + frontend
```

## 🎬 Démo

Un environnement de démonstration autonome, avec données factices
réinitialisables.

```bash
LA_RUCHE__APP__DEMO_MODE=true docker compose up --build
```

- Application : `http://localhost:8080` (Caddy, HTTP) ou `https://localhost:443` (HTTPS).
- Console RustFS : `http://localhost:9001` (stockage : port 9000).
- La base est (re)jouée depuis `backend/seeds/demo.sql`. L'endpoint administrateur `POST /admin/reset-demo` réinitialise la démo.

Comptes de démonstration dans `docs/DEV_ACCOUNTS.md`. Mot de passe commun
`Demo1234!`. Syndic : `alice.martin@laruche.test`.

## 🏭 Production

```bash
docker compose -f docker-compose.yml -f docker-compose.prod.yml up -d
```

- Image de production : `docker.io/damru/la-ruche`.
- Ports PostgreSQL et RustFS non exposés publiquement ; l'application est servie par Caddy sur 443 (HTTPS via ACME si un domaine est configuré dans le Caddyfile) et sur 8080 (HTTP interne).
- Surchargez impérativement les secrets par variables d'environnement : `JWT_SECRET`, `POSTGRES_PASSWORD`, `S3_ACCESS_KEY_ID`, `S3_SECRET_ACCESS_KEY`.
- Logs applicatifs JSON en rotation (50 Mo × 5), `RUST_LOG=info`.

## ⚙️ Variables de configuration

La configuration suit le préfixe `LA_RUCHE__` (structure
`LA_RUCHE__SECTION__CLE`, ex. `LA_RUCHE__APP__DEMO_MODE`). Voir `config/`
et `docker-compose.yml` dans le dépôt.

## 📚 Documentation complète

- [docs/ARCHITECTURE.md](https://github.com/damru/la-ruche/blob/main/docs/ARCHITECTURE.md) : architecture technique.
- [docs/PRD.md](https://github.com/damru/la-ruche/blob/main/docs/PRD.md) et [docs/EPICS.md](https://github.com/damru/la-ruche/blob/main/docs/EPICS.md) : produit et épopées.
- [docs/DESIGN.md](https://github.com/damru/la-ruche/blob/main/docs/DESIGN.md) : design system.
- [docs/LEGAL.md](https://github.com/damru/la-ruche/blob/main/docs/LEGAL.md) : couverture légale, article par article.
- [docs/specs/](https://github.com/damru/la-ruche/tree/main/docs/specs), [docs/adr/](https://github.com/damru/la-ruche/tree/main/docs/adr), [docs/ddr/](https://github.com/damru/la-ruche/tree/main/docs/ddr) : implémentation.

## 🤝 Contribuer

Voir [CONTRIBUTING.md](https://github.com/damru/la-ruche/blob/main/CONTRIBUTING.md).
Pull requests vers `main`, commits au format Conventional Commits.
