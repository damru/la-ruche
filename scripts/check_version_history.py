#!/usr/bin/env python3
"""« On ne réécrit jamais une ligne du lock » — propriété d'HISTORIQUE.

`check_version.py` contrôle l'état : les octets présents sont ceux du dernier
enregistrement, et le commit nommé par chaque ligne porte bien ces octets. Il ne
peut pas prouver que la ligne n'a jamais été réécrite, parce qu'un éditeur qui
change le fichier ET la ligne puis commite laisse un état parfaitement cohérent
si le commit nommé est un commit postérieur.

Ce contrôle-ci lit le diff, donc il porte sur l'historique :

  HISTORIQUE oui — toute ligne de `legal/versions.lock` présente dans le commit
             de base doit se retrouver identique dans le head.
  ÉTAT       non — c'est le rôle de `check_version.py`.
  ÉCRITURE   non — le seed applicatif tient le registre côté base, insert-only.

UNE SEULE EXCEPTION, et elle est nommée dans le format : la 4e colonne d'un
enregistrement (`<version> <sha256> <date> <commit|null>`) ne peut pas être
connue au moment où la ligne est écrite — le commit qui la contient n'existe pas
encore. Une ligne née avec `null` peut donc être complétée une fois, à condition
que version, sha256 et date restent identiques à l'octet. Compléter est permis,
publier faux ne l'est pas : changer le sha256 d'une ligne, même née `null`,
est un échec.

    python3 scripts/check_version_history.py --base <sha> --head <sha>

Exit 0 = le lock n'a fait que grandir (ou compléter des ancrages). Exit 1 = une
ligne publiée a été retirée ou réécrite.
"""
from __future__ import annotations

import argparse
import subprocess
import sys

LOCK = "legal/versions.lock"
COMPLETABLE = {"null", "-", ""}


def git(*args: str) -> str:
    return subprocess.run(("git",) + args, capture_output=True, text=True, check=True).stdout


def is_record(line: str) -> bool:
    body = line[1:].strip()
    return bool(body) and not body.startswith("#")


def fields(line: str) -> list[str]:
    return line[1:].strip().split()


def is_completion(removed: str, added: list[str]) -> bool:
    """The 4th column may only be filled in; the three others are published."""
    old = fields(removed)
    if len(old) < 4 or old[3] not in COMPLETABLE:
        return False
    return any(fields(a)[:3] == old[:3] and len(fields(a)) >= 4 for a in added)


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--base", required=True)
    parser.add_argument("--head", required=True)
    args = parser.parse_args()

    if set(args.base) == {"0"}:
        print(f"{LOCK} : base nulle (branche neuve) — rien à comparer")
        return 0

    errs, notes = [], []
    commits = git("rev-list", "--reverse", f"{args.base}..{args.head}").split()
    total = 0
    for commit in commits:
        # Chaque commit est comparé à SON parent : une ligne ajoutée puis réécrite
        # dans la même branche ne laisse aucune trace dans un diff base...head.
        diff = git("show", "--unified=0", "--no-color", "--format=", commit, "--", LOCK)
        removed = [l for l in diff.splitlines() if l.startswith("-") and not l.startswith("---")]
        added = [l for l in diff.splitlines() if l.startswith("+") and not l.startswith("+++")]
        total += len(removed)
        for line in removed:
            if not is_record(line):
                notes.append(f"[note] {commit[:7]} retire un commentaire : {line[1:].strip()[:50]}")
            elif is_completion(line, added):
                notes.append(f"[completion] {commit[:7]} inscrit l'ancrage de {fields(line)[0]} — "
                             f"version, sha256 et date inchangés")
            else:
                errs.append(f"[rewrite] {commit[:7]} retire ou réécrit un enregistrement publié : "
                            f"{line[1:].strip()[:80]}")

    for e in errs:
        print(e)
    for n in notes:
        print(n)
    print(f"{len(commits)} commit(s), {total} ligne(s) retirée(s) sur {args.base[:7]}...{args.head[:7]} — "
          f"{'ajouts seulement' if not errs else str(len(errs)) + ' ERREUR(S)'}")
    return 1 if errs else 0


if __name__ == "__main__":
    sys.exit(main())
