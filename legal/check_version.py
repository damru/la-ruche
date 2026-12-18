#!/usr/bin/env python3
"""Référentiel intact ? — contrôle d'ÉTAT, et de son ancrage.

Dire sur quoi un contrôle porte, toujours, avant de l'écrire (règle 11 de @dewey) :

  ÉTAT       oui — les octets de `deadlines.json` sont ceux de la dernière version
             enregistrée, `schema_version` concorde, les versions sont uniques et
             croissantes, et l'ANCRAGE tient (voir plus bas).
  HISTORIQUE non — « on ne réécrit jamais une ligne du lock » est une propriété du
             diff, pas du contenu. Un contrôle d'état ne peut pas la prouver : qui
             édite le fichier ET réécrit la ligne correspondante passerait. Ça se
             vérifie dans le diff (`git diff --unified=0`, aucune ligne `-`), pas ici.
  ÉCRITURE   non — le seed applicatif tient le registre côté base, insert-only.

L'ANCRAGE est ce qui fait de ce script autre chose qu'une comparaison d'un fichier
avec lui-même : chaque ligne du lock peut nommer le commit où la version a été
publiée, et un commit est immuable. Donc `sha256(git cat-file -p <commit>:legal/
deadlines.json)` doit rendre le hash enregistré. Conséquence : réécrire le fichier
ET la ligne ne suffit plus, il faudrait qu'un commit déjà publié porte les nouveaux
octets — ce qui est une autre version, donc une autre ligne.

Pour publier une évolution : bumper `schema_version`, AJOUTER une ligne (jamais
réécrire), commiter, puis inscrire le commit dans cette ligne au commit suivant.

Exit 0 = état cohérent. Exit 1 = une version publiée a été touchée.
"""
import hashlib
import os
import re
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
REF = os.path.join(HERE, "deadlines.json")
LOCK = os.path.join(HERE, "versions.lock")
errs, notes = [], []

records, order = [], []
if not os.path.exists(LOCK):
    print(f"[lock] {os.path.basename(LOCK)} introuvable — sans registre, une version "
          f"publiée n'est plus protégée")
    sys.exit(1)
for n, line in enumerate(open(LOCK, encoding="utf-8"), 1):
    s = line.strip()
    if not s or s.startswith("#"):
        continue
    records.append(s)
    parts = s.split()
    if len(parts) < 3:
        errs.append(f"[lock:{n}] ligne illisible : {s!r}")
        continue
    ver, digest = parts[0], parts[1]
    if not re.fullmatch(r"[0-9a-f]{64}", digest):
        errs.append(f"[lock:{n}] sha256 mal formé pour la version {ver}")
    order.append(ver)

if not records:
    errs.append("[lock] registre vide — la première version publiée doit y figurer")

seen = set()


def key(v):
    try:
        return tuple(int(x) for x in v.split("."))
    except ValueError:
        return (0,)


for v in order:
    if v in seen:
        errs.append(f"[lock] version {v} présente deux fois — append-only, pas un upsert")
    seen.add(v)
for a, b in zip(order, order[1:]):
    if key(b) <= key(a):
        errs.append(f"[lock] {b} n'est pas postérieure à {a} — ordre des versions rompu")

# --- état : les octets présents sont-ils ceux du dernier enregistrement ? ---
if records:
    last = records[-1].split()
    if not os.path.exists(REF):
        errs.append(f"[missing] {os.path.basename(REF)} introuvable — le lock déclare "
                    f"{last[0]} mais les octets n'existent pas")
    else:
        raw = open(REF, "rb").read()
        text = raw.decode("utf-8")
        cur = hashlib.sha256(raw).hexdigest()
        if cur != last[1]:
            got = re.search(r'"schema_version"\s*:\s*"([^"]+)"', text)
            got = got.group(1) if got else "?"
            if got == last[0]:
                errs.append(f"[edition] deadlines.json modifié sans nouvelle version "
                            f"(version toujours {last[0]}, octets {cur[:16]}… ≠ "
                            f"{last[1][:16]}…) : bump schema_version ET ajoute une ligne")
            else:
                errs.append(f"[edition] version {got} déclarée mais absente du lock "
                            f"(dernier enregistrement : {last[0]})")
        if not re.search(rf'"schema_version"\s*:\s*"{re.escape(last[0])}"', text):
            errs.append(f"[version] schema_version du fichier ≠ dernier enregistrement {last[0]}")

# --- ancrage : le commit nommé est immuable, son blob doit porter ce hash ---
top = subprocess.run(["git", "-C", HERE, "rev-parse", "--show-toplevel"],
                     capture_output=True, text=True)
if top.returncode != 0:
    notes.append("[anchor] hors dépôt git — ancrage non vérifié (attendu hors clone)")
else:
    topdir = top.stdout.strip()
    rel = os.path.relpath(REF, topdir)
    for rec in records:
        parts = rec.split()
        version, digest = parts[0], parts[1]
        if len(parts) < 4 or parts[3] in {"-", "null"}:
            notes.append(f"[anchor] {version} sans commit inscrit — ancrage non vérifié")
            continue
        commit = parts[3]
        blob = subprocess.run(["git", "-C", topdir, "cat-file", "-p", f"{commit}:{rel}"],
                              capture_output=True)
        if blob.returncode != 0:
            errs.append(f"[anchor] commit {commit} introuvable dans ce clone (superficiel ?) — "
                        f"l'ancrage de {version} n'est pas vérifiable ici : `git fetch --unshallow`")
            continue
        if hashlib.sha256(blob.stdout).hexdigest() != digest:
            errs.append(f"[anchor] {commit} porte d'autres octets que {digest[:16]}… "
                        f"pour la version {version} — la ligne du lock a été réécrite")

for e in errs:
    print(e)
for n in notes:
    print(n)
print(f"{len(records)} version(s) publiée(s) — {'OK' if not errs else str(len(errs)) + ' ERREUR(S)'}")
sys.exit(1 if errs else 0)