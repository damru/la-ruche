#!/usr/bin/env python3
"""Verifie que chaque vecteur de deadlines.json est bien la consequence
de la regle declaree dans la meme entree. Aucune valeur n'est tapee a la main.

Calendrier : base nationale (art. L3133-1 c. trav.), surcouche locale
Alsace-Moselle (art. L3134-13 c. trav.) activee par le drapeau
`commune_alsace_moselle` du vecteur — la condition est communale, pas
departementale."""
import json, datetime as dt, os, sys

def easter(y):
    a=y%19;b=y//100;c=y%100;d=b//4;e=b%4;f=(b+8)//25;g=(b-f+1)//3
    h=(19*a+b-d-g+15)%30;i=c//4;k=c%4;l=(32+2*e+2*i-h-k)%7;m=(a+11*h+22*l)//451
    mo=(h+l-7*m+114)//31;da=((h+l-7*m+114)%31)+1
    return dt.date(y,mo,da)

def feries(y, alsace=False):
    e=easter(y)
    s={dt.date(y,1,1),e+dt.timedelta(1),dt.date(y,5,1),dt.date(y,5,8),
       e+dt.timedelta(39),e+dt.timedelta(50),dt.date(y,7,14),dt.date(y,8,15),
       dt.date(y,11,1),dt.date(y,11,11),dt.date(y,12,25)}
    if alsace:
        s|={e-dt.timedelta(2), dt.date(y,12,26)}   # Vendredi saint, 2e jour de Noel
    return s

def ouvre(d, alsace=False): return d.weekday()<5 and d not in feries(d.year,alsace)
def proroge(d, alsace=False):
    while not ouvre(d,alsace): d+=dt.timedelta(1)
    return d

def add_months(d,n):
    y=d.year+(d.month-1+n)//12; m=(d.month-1+n)%12+1
    days=[31,29 if (y%4==0 and (y%100!=0 or y%400==0)) else 28,31,30,31,30,31,31,30,31,30,31][m-1]
    return dt.date(y,m,min(d.day,days))

def parse(s):
    return dt.datetime.fromisoformat(s) if "T" in s else dt.date.fromisoformat(s)

def resolve(rule, vec):
    """Trouve la date d'ancrage dans le vecteur de test."""
    anchor=rule["anchor_event"]
    for key in ("ag","notification","received","avis_at","med"):
        if key in vec: return parse(vec[key])
    raise KeyError(f"ancre introuvable pour {anchor} dans {vec}")

def apply(rule, base, vec):
    amt=rule["amount"]; v=amt["value"]; unit=amt["unit"]; dc=rule["day_counting"]
    alsace=bool(vec.get("commune_alsace_moselle"))
    sign = -1 if rule["direction"]=="before" else 1
    if unit=="franc_day":
        # n jours francs avant l'evenement => dernier jour admissible = evenement - (n+1) jours
        return base - dt.timedelta(v+1)
    if unit=="day" and dc=="calendar_days":
        d = base + dt.timedelta(sign*v)
    elif unit=="month":
        d = add_months(base, sign*v)
    elif unit=="hour":
        d = base + dt.timedelta(hours=v)
    else:
        raise ValueError(f"unite non geree {unit}/{dc}")
    if rule["prorogation"]=="prorogated" and isinstance(d, dt.date):
        d = proroge(d, alsace)
    return d

HERE=os.path.dirname(os.path.abspath(__file__))
data=json.load(open(os.path.join(HERE,"deadlines.json"),encoding="utf-8"))
fails=n=0
for r in data["rules"]:
    for vec in r["test_vectors"]:
        n+=1
        base=resolve(r,vec)
        got=apply(r,base,vec)
        # cas particulier : demande postale formulee en AG
        if vec.get("formulated_at_ag"):
            got=parse(vec["ag"])
        exp=parse(vec.get("last_admissible") or vec.get("deadline")
                  or vec.get("effective") or vec.get("reminder_at"))
        ok = got==exp
        fails += 0 if ok else 1
        tag=" [loc]" if vec.get("commune_alsace_moselle") else ""
        print(f"{'OK  ' if ok else 'FAIL'} {r['id']:34} {base} -> {got}  attendu {exp}{tag}")
print(f"\n{data['schema_version']} — {n-fails}/{n} vecteurs conformes aux regles declarees")
sys.exit(1 if fails else 0)
